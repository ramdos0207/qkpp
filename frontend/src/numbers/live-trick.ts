// The field and comparison use only public moves. These are
// reminders for the standard rule. An organizer can still record a hand
// from another ruleset without changing the independent primality verdict.
import { beatsField } from '../play/draft'
import { readScore, recoverHand, type Step } from './sheet'
import type { Reading } from './board'

export type Entry = {
  line: string
  seat: number
  values: number[]
  reading?: Reading
}
type Field = { seat: number; value: string; count: number }
export type Trick = { field?: Field; passed: number; revolution: boolean; cleared: string }
type Recorded = { draw: string; turn: Step; steps: Step[] }
const parsed = new WeakMap<Entry, Recorded>()

// An opening win can end the game before the other player has a turn.
// Preserve seats for approval and reconstruction without inventing a pass.
export function scoreText(
  log: Entry[],
  players: { name: string }[],
  complete: boolean,
  hands?: string[],
) {
  const moves = log.map((e) => e.line).join('\n')
  if (hands)
    return [...players.map((p, i) => p.name.trim() + ':(' + hands[i] + ')'), moves]
      .join('\n')
      .trimEnd()
  if (!complete || new Set(log.map((e) => e.seat)).size === players.length) return moves
  return [...players.map((p) => p.name.trim() + ':()'), moves].join('\n')
}

export function recoverDeal(log: Entry[], names: string[], remaining: string) {
  try {
    const score = readScore(log.map((e) => e.line).join('\n'), names)
    let error = ''
    const hands = score.people.map((p, seat) => {
      if (!p.out && !remaining) return ''
      try {
        return recoverHand(score, seat, p.out ? '' : remaining).join('')
      } catch (e) {
        // Keep every seat that can be reconstructed, even while the last
        // player's remaining cards are incomplete.
        if (!error) error = p.name + '　' + (e as Error).message
        return ''
      }
    })
    return { hands, error }
  } catch (e) {
    return { hands: undefined, error: (e as Error).message }
  }
}

export function decode(entry: Entry): Recorded {
  const known = parsed.get(entry)
  if (known) return known
  const { steps } = readScore(entry.line)
  const turn = steps.at(-1)!
  const draw = steps[0].action.type === 'draw' ? steps[0].drawn.join('') : ''
  const row = { draw, turn, steps }
  parsed.set(entry, row)
  return row
}

export function track(log: Entry[], seats: number): Trick | undefined {
  let field: Field | undefined
  const passed = new Set<number>()
  let finished = 0
  let ownerOut = false
  let revolution = false
  let cleared = ''
  try {
    for (const entry of log) {
      const { turn } = decode(entry)
      const { seat } = entry
      cleared = ''
      if (turn.out) finished++
      if (turn.penalty || ['pass', 'timeout'].includes(turn.action.type)) {
        if (field && seat !== field.seat) passed.add(seat)
        if (field && passed.size >= seats - finished - (ownerOut ? 0 : 1)) {
          cleared = '全員パス'
          field = undefined
          passed.clear()
        }
      } else if (turn.action.type === 'play') {
        passed.clear()
        const role = turn.action.factors?.length ? '' : turn.value
        if (role === '1729') revolution = !revolution
        if (role === 'X' || role === '57') {
          field = undefined
          cleared = role
        } else {
          field = { seat, value: turn.value, count: turn.action.cards!.length }
          ownerOut = turn.out
        }
      }
    }
    return { field, passed: passed.size, revolution, cleared }
  } catch {
    return undefined
  }
}

export function comparison(trick: Trick | undefined, record: string, value: string) {
  const field = trick?.field
  if (!field || !record || !value) return ''
  const count = record.split(/[|=]/)[0].length
  if (count !== field.count)
    return '場は' + field.count + '枚、宣言は' + count + '枚です。標準では場と同じ枚数で返します。'
  if (value !== 'X' && !/^\d+$/.test(value)) return ''
  if (!beatsField(value, field.value, trick.revolution))
    return (
      '標準では' +
      (trick.revolution ? '革命中のため' : '') +
      field.value +
      'より' +
      (trick.revolution ? '小さい' : '大きい') +
      '数で返します。'
    )
  return ''
}

export function redraft(entry: Entry) {
  const { draw, turn } = decode(entry)
  const input = turn.action.type === 'play' ? turn.text.split(/[|,#]/)[0] : ''
  return {
    input,
    draw,
    award: turn.out,
    mistake: turn.penalty,
    penalties: turn.penalty ? turn.drawn.join('') : '',
    jokerValues: turn.action.jokers ?? [],
  }
}
