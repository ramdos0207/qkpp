import type { Settings, View } from '../rules/types'
import { ranks, suits, suitMarks } from './draft'
import { ruleValue } from './setup'

export function mark(card: string, color: boolean) {
  const suit = suits.indexOf(card[1])
  if (suit < 0) return ''
  return color ? (suit === 1 || suit === 2 ? '赤' : '黒') : suitMarks[suit]
}

const bit = (card: string) => 1 << (ranks.indexOf(card[0]) - 1)
export const matchesMask = (cards: string[], mask: number) => cards.some((c) => mask & bit(c))

// Match the public history used by the bundled examples. A pass may close
// a trick, but never replaces the last accepted play. Initial fields edited
// without a log must not invent a preceding play.
function recent(log: View['log'], count: number) {
  const moves = []
  let age = 0
  for (let i = log.length - 1; i >= 0 && moves.length < count; i--) {
    const m = log[i]
    if (m.clear) age++
    if (m.action.type === 'play' && !m.penalty && m.action.cards?.length)
      moves.push({ cards: m.action.cards, age })
  }
  return moves
}

type Limit = { label: string; rejects: (cards: string[], used: number) => boolean }

function prohibit(mask: number, numbers: boolean, finish = 0): Limit {
  const names = Array.from(ranks.slice(1))
    .filter((c) => bit(c) & mask)
    .map((c) => (numbers && c !== 'X' ? ranks.indexOf(c) : c))
  return {
    label: names.join('・') + 'は不可' + (finish ? '（全部出し可）' : ''),
    rejects: (cards, used) => used !== finish && matchesMask(cards, mask),
  }
}

/** Use the same conditions for the table and for feedback while composing.
 * The right-hand side is only counted for the all-cards exception. */
export function temporaryLimits(
  cfg: Settings,
  view: View,
  names: (string | undefined)[],
  numbers: boolean,
): Limit[] {
  const lock = !!view.field && names.includes('同じマークで縛り')
  const block = names.includes('一手だけ札を禁止')
  const seal = !view.field && names.includes('前の場の札を封じる')
  if (!lock && !block && !seal) return []
  const needed = lock ? ruleValue(cfg, 'lockAfter') : 1
  const history = recent(view.log, needed)
  const last = history[0]
  if (!last) return []
  const limits: Limit[] = []
  if (lock && history.length === needed) {
    const color = !!ruleValue(cfg, 'lockMark')
    const wild = !!ruleValue(cfg, 'lockWild')
    const target = mark(last.cards[0], color)
    if (target && history.every((m) => !m.age && mark(m.cards[0], color) === target)) {
      limits.push({
        label: '先頭は' + target + (wild ? '（X可）' : ''),
        rejects: ([first]) => !(wild && first === 'X') && mark(first, color) !== target,
      })
    }
  }
  if (
    block &&
    (!last.age || ruleValue(cfg, 'blockCarry')) &&
    matchesMask(last.cards, ruleValue(cfg, 'blockTrigger'))
  ) {
    const forbidden = ruleValue(cfg, 'blockNext')
    if (forbidden) limits.push(prohibit(forbidden, numbers))
  }
  if (seal && last.age === 1) {
    const part = ruleValue(cfg, 'sealPart')
    const sealed =
      part === 0 ? last.cards.slice(0, 1) : part === 1 ? last.cards.slice(-1) : last.cards
    const all = ruleValue(cfg, 'sealFinish') ? view.hands[view.turn].length : 0
    limits.push(
      prohibit(
        sealed.reduce((mask, c) => mask | bit(c), 0),
        numbers,
        all,
      ),
    )
  }
  return limits
}
