import type { MoveRecord } from '../rules/types'
import { changesOrder } from './draft'

const groups = {
  play: '出した手',
  factors: '合成数出し',
  clear: '場流し',
  revolution: '革命・革命返し',
  draw: 'ドロー',
  effect: '追加ドローを発動',
  target: '追加ドローの対象',
  pass: 'パス',
  error: '誤宣言',
  timeout: '時間切れ',
  give: '渡す',
  receive: '受け取り',
  discard: '捨てる',
}
export type Category = keyof typeof groups
type Bucket = { category: Category; label: string; indices: number[] }

function playedCount(m: MoveRecord) {
  return (
    (m.action.cards?.length ?? 0) +
    (m.action.factors ?? []).reduce((n, f) => n + f.cards.length + f.exponent.length, 0)
  )
}

// Read the public result only. Work backwards from the actual final hand,
// which also works for handicap deals, switched seats and mid-game practice.
// Positions are absolute, so a chart point links to the same replay index.
export function handFlow(
  log: MoveRecord[],
  start: number,
  seat: number,
  remaining: number,
  practice: boolean,
  initialRevolution?: boolean,
) {
  const buckets = (Object.keys(groups) as Category[]).map(
    (category) => ({ category, label: groups[category], indices: [] }) as Bucket,
  )
  const events = new Map(buckets.map((b) => [b.category, b.indices]))
  const counts = [remaining]
  let known = true
  let played = 0
  let penalty = 0
  let extra = 0
  let current = remaining
  let peak = current
  let biggest = 0
  let biggestIndex = start
  for (let index = log.length - 1; index >= start; index--) {
    const m = log[index]
    const type = m.action.type
    const mark = (category: Category) => events.get(category)!.push(index + 1)
    if (m.drawTo != null) {
      if (m.seat === seat) mark('effect')
      if (m.drawTo === seat) {
        const received = m.drawCount ?? 0
        extra += received
        current -= received
        mark('target')
      }
    }
    if (type === 'give') {
      // Old logs did not record who received the card. A guess can distort
      // the whole line, especially after a reversal or a resignation.
      if (m.giveTo == null) known = false
      if (m.giveTo === seat) {
        current--
        mark('receive')
      }
    }
    if (m.seat === seat) {
      current -= m.drawn.length
      if (type === 'play') {
        if (m.penalty) {
          penalty += m.drawn.length
          mark('error')
        } else {
          const n = playedCount(m)
          current += n
          played += n
          mark('play')
          if (n >= biggest) {
            biggest = n
            biggestIndex = index + 1
          }
          if (m.action.factors?.length) mark('factors')
          if (m.clear) mark('clear')
          const flipped =
            index === 0 && initialRevolution !== undefined
              ? initialRevolution !== m.revolution
              : changesOrder(log, index, practice)
          if (flipped) mark('revolution')
        }
      } else if (type !== 'leave') {
        if (type === 'give' || type === 'discard') current++
        mark(type)
      }
    }
    if (current < 0) known = false
    peak = Math.max(current, peak)
    counts.push(current)
  }
  for (const bucket of buckets) bucket.indices.reverse()
  return {
    choices: buckets.filter((b) => b.indices.length),
    counts: known ? counts.reverse() : [],
    peak,
    played,
    penalty,
    extra,
    biggest,
    biggestIndex,
  }
}

// Piecewise constant between moves. A long spell of waiting takes one line,
// independent of the number of turns at other seats.
export function handLine(counts: number[], peak: number) {
  if (counts.length < 2) return ''
  const y = (n: number) => Math.round(96 - (92 * n) / Math.max(1, peak))
  let line = 'M0 ' + y(counts[0])
  for (let i = 1; i < counts.length; i++) {
    if (counts[i] === counts[i - 1]) continue
    line += 'H' + ((1000 * i) / (counts.length - 1)).toFixed(1) + 'V' + y(counts[i])
  }
  return line + 'H1000'
}
