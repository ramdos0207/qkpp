export interface Play {
  number: string
  text: string
  prime: boolean
  probable?: boolean
  special: boolean
  values: number[]
}
export type Goal = 'quick' | 'short' | 'control'
export interface SetOfPlays {
  moves: Play[]
  partial: boolean
  joker: boolean
}

export const face = (play: Play) => play.text.split('=')[0]
export const ranksUsed = (play: Play) => play.text.replace(/[=*^]/g, '')
export const notation = (play: Play) => play.text + play.values.map((n) => '|X=' + n).join('')
export const isCut = (play: Play) => play.text === 'X' || (play.special && play.number === '57')
export const strength = (play: Play, reverse = false) => {
  if (isCut(play)) return 3
  if (play.special) return 1
  const threshold = reverse ? [0, 2, 13, 113, 1123] : [0, 13, 1213, 131011, 13101211]
  const limit = threshold[face(play).length]
  return limit && (reverse ? Number(play.number) <= limit : Number(play.number) >= limit) ? 2 : 0
}
export interface Grouping {
  plays: Play[]
  extra: string
}

type Piece = { play: Play; masks: number[]; value: number; id: number }
type Path = { ids: number[]; spare: number; cost: number; key: string }
const empty: Path = { ids: [], spare: 0, cost: 0, key: '' }

function cost(play: Play, goal: Goal, reverse = false) {
  const n = face(play).length
  const penalty = Number(play.text.includes('=')) * 3 + play.values.length * 2
  const length = Math.max(0, play.number.length - 3)
  switch (goal) {
    case 'control':
      return 120 - 35 * strength(play, reverse) + penalty + length
    case 'short':
      return 12 + length * 12 + n * n + penalty - strength(play, reverse)
    default:
      return 600 + penalty + length - strength(play, reverse) * 4
  }
}

function bits(n: number) {
  let count = 0
  for (; n; n &= n - 1) count++
  return count
}

/** A state tracks physical cards, including duplicates. Spend the lowest
 * remaining bit of each rank first so equivalent suit choices share a state.
 * Every branch consumes its pivot or leaves that card unmatched. */
export function group(hand: string, plays: Play[], goal: Goal, reverse = false) {
  if (hand.length > 14 || !hand.length) throw new Error('手札は1〜14枚です。')
  const full = (1 << hand.length) - 1
  const rank = (v: string) => Array.from(hand).reduce((m, c, i) => (c === v ? m | (1 << i) : m), 0)
  const sets = new Map<string, Piece>()
  for (const play of plays) {
    const cards = Array.from(ranksUsed(play)).sort().join('')
    const value = cost(play, goal, reverse)
    const old = sets.get(cards)
    if (old && old.value <= value) continue
    const masks = Array.from(cards, rank)
    if (!masks.length || masks.some((m) => m === 0)) continue
    sets.set(cards, { play, masks, value, id: 0 })
  }
  const parts = [...sets.values()].sort(
    (a, b) => b.masks.length - a.masks.length || a.value - b.value,
  )
  const bins: Piece[][] = Array.from(hand, () => [])
  parts.forEach((part, i) => {
    part.id = i
    const union = part.masks.reduce((m, x) => m | x, 0)
    for (let k = 0; k < hand.length; k++) if (union & (1 << k)) bins[k].push(part)
  })
  const order = bins.map((_, i) => i).sort((a, b) => bins[a].length - bins[b].length)
  const memo = new Map<number, Path[]>([[0, [empty]]])
  let work = 0,
    partial = false
  function solve(mask: number): Path[] {
    const cached = memo.get(mask)
    if (cached) return cached
    const pivot = order.find((i) => mask & (1 << i))!
    const best: Path[] = []
    const seen = new Set<string>()
    function offer(next: Path) {
      if (seen.has(next.key) || (best.length === 4 && best[3].cost <= next.cost)) return
      seen.add(next.key)
      best.push(next)
      best.sort((a, b) => a.cost - b.cost)
      if (best.length > 4) best.pop()
    }
    for (const part of bins[pivot]) {
      if (++work > 380000) {
        partial = true
        break
      }
      let rest = mask
      for (const need of part.masks) {
        const free = rest & need
        if (!free) {
          rest = -1
          break
        }
        rest ^= free & -free
      }
      if (rest < 0 || rest & (1 << pivot)) continue
      for (const tail of solve(rest)) {
        const score = tail.cost + part.value
        if (best.length === 4 && score >= best[3].cost) break
        const ids = [part.id, ...tail.ids].sort((a, b) => a - b)
        offer({ ids, spare: tail.spare, cost: score, key: ids.join(',') })
      }
    }
    if (best.length < 4 || best.at(-1)!.spare) {
      const bit = 1 << pivot
      for (const tail of solve(mask ^ bit)) {
        offer({ ...tail, spare: tail.spare | bit, cost: tail.cost + 10000 })
      }
    }
    memo.set(mask, best)
    return best
  }
  const paths = solve(full)
  const options = paths
    .filter((p) => p.ids.length && bits(p.spare) === bits(paths[0].spare))
    .map((p) => {
      const plays = p.ids.map((i) => parts[i].play)
      // Present the most reliable lead-taking move just before the last group.
      plays.sort(
        (a, b) => strength(a, reverse) - strength(b, reverse) || face(a).length - face(b).length,
      )
      if (plays.length >= 2 && strength(plays.at(-1)!, reverse) > 0)
        plays.splice(plays.length - 2, 0, plays.pop()!)
      return {
        plays,
        extra: Array.from(hand)
          .filter((_, i) => p.spare & (1 << i))
          .join(''),
      }
    })
  return { options, partial, candidates: plays.length }
}
