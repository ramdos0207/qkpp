import type { Action, MoveRecord } from '../rules/types'

export type Picked = { index: number; card: string; as: number | null }
export type Checked = { action: Action; move?: MoveRecord; rejected?: string }
export const maxOrders = 336

// Enumerate physical cards rather than numeric strings. A user rule may
// distinguish suits or inspect the position of a joker. Two equal copies
// can still represent the same declaration and must only be tried once.
export function orders(picks: Picked[], symbolsOnly: boolean): Action[] | null {
  if (!picks.length) return []
  if (picks.length > 5) return null
  const declare = !symbolsOnly && picks.length > 1
  const all = new Map<string, Action>()
  const visit = (rest: Picked[], cards: string[], jokers: number[]) => {
    if (all.size > maxOrders) return
    if (rest.length === 0) {
      const key = cards.join('') + '/' + jokers.join(',')
      all.set(key, { type: 'play', cards, jokers, factors: [] })
      return
    }
    const seen = new Set<string>()
    for (const [i, p] of rest.entries()) {
      const key = p.card + (p.as ?? '*')
      if (seen.has(key)) continue
      seen.add(key)
      const next = rest.filter((_, j) => i !== j)
      const chosen = [...cards, p.card]
      if (declare && p.card === 'X') {
        for (let n = cards.length ? 0 : 1; n <= 13; n++) {
          if (p.as === null || p.as === n) visit(next, chosen, [...jokers, n])
        }
      } else visit(next, chosen, jokers)
      if (all.size > maxOrders) return
    }
  }
  visit(picks, [], [])
  return all.size > maxOrders ? null : Array.from(all.values())
}

export function resultLabel(check: Checked, revolution: boolean) {
  const m = check.move
  if (!m) return '出せない'
  if (m.penalty) return '誤宣言・' + m.drawn.length + '枚引く'
  const effects = []
  if (m.clear) effects.push('場流し')
  if (m.revolution !== revolution) effects.push(m.revolution ? '革命' : '革命返し')
  if (m.out) effects.push('上がり')
  return effects.join('・') || '出せる'
}

export function filters(revolution: boolean) {
  return [
    { name: 'すべて', matches: (_: Checked) => true },
    { name: '出せる', matches: (r: Checked) => r.move && !r.move.penalty },
    { name: '場流し', matches: (r: Checked) => r.move?.clear },
    { name: '革命', matches: (r: Checked) => r.move && r.move.revolution !== revolution },
    { name: '上がり', matches: (r: Checked) => r.move?.out },
    { name: '誤宣言', matches: (r: Checked) => r.move?.penalty },
    { name: '出せない', matches: (r: Checked) => !r.move },
  ]
}
