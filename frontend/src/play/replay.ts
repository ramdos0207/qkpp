import { cardsOnly } from './mode'
import type { MoveRecord } from '../rules/types'
import type { Active } from './api'
import { changesOrder } from './draft'
import { played } from './highlights'

export function replayPath(id: string, index: number, hidden = false, key = '') {
  return '/replay/' + id + '/' + index + (hidden ? '/hand' : '') + (key ? '/' + key : '')
}

export function positionLabel(index: number, total: number) {
  return index === total ? '終局' : index === 0 ? '配札直後' : index + 1 + '手目の前'
}

export type MoveFilter =
  | 'all'
  | 'play'
  | 'flag'
  | 'effect'
  | 'out'
  | 'factor'
  | 'joker'
  | 'penalty'
  | 'draw'
  | 'extra'
  | 'lead'
  | 'pass'
  | 'transfer'

function normalized(text: string) {
  return text
    .replace(/[⁰¹²³⁴⁵⁶⁷⁸⁹]+/g, '^$&')
    .normalize('NFKC')
    .toUpperCase()
    .replace(/\s/g, '')
    .replaceAll('×', '*')
}

/** A finished game never changes. Index the actual declaration, the displayed
 * expression (including X values), and its decimal value once per replay. */
export function searchTerms(room: Active) {
  const { base } = room.config.settings
  const symbols = cardsOnly(room.config.settings)
  return room.view.log.map((m) => {
    const parts = [m.text]
    if (m.action.type === 'play' && !symbols) {
      parts.push(m.value, played(m.action, false, base).text)
    }
    return normalized(parts.join('\n|\n'))
  })
}

/** Move N happened at position N-1. Seeking to a move should show what the
 * player had to work with, not the position after the decision. */
export function positions(
  log: MoveRecord[],
  seat: number,
  filter: MoveFilter,
  flagged: Set<number>,
  practice = false,
  query = '',
  terms: string[] = [],
) {
  const result: number[] = []
  const needle = normalized(query)
  for (let i = 0; i < log.length; i++) {
    const m = log[i]
    if (seat >= 0 && m.seat !== seat) continue
    if (needle && !(terms[i] ?? normalized(m.text)).includes(needle)) continue
    if (filter === 'play' && m.action.type !== 'play') continue
    if (filter === 'factor' && !m.action.factors?.length) continue
    if (
      filter === 'joker' &&
      !(m.action.type === 'play' && (m.action.cards?.includes('X') || m.action.jokers?.length))
    )
      continue
    if (filter === 'draw' && m.action.type !== 'draw') continue
    if (filter === 'extra' && m.drawTo == null) continue
    if (filter === 'lead' && m.leadTo == null) continue
    if (filter === 'pass' && !['pass', 'timeout'].includes(m.action.type)) continue
    if (filter === 'transfer' && !['give', 'discard'].includes(m.action.type)) continue
    if (filter === 'penalty' && !m.penalty) continue
    if (filter === 'flag' && !flagged.has(i)) continue
    if (filter === 'effect' && !m.clear && !changesOrder(log, i, practice)) continue
    if (filter === 'out' && !m.out) continue
    result.push(i)
  }
  return result
}

// The final result trivially changes the estimate to 0 or 100, so skip it.
export function swing(log: MoveRecord[], history: number[][], seat: number) {
  let found
  for (let i = 0; i < log.length - 1 && i + 1 < history.length; i++) {
    if (log[i].action.type !== 'play' || log[i].out) continue
    const delta = history[i + 1][seat] - history[i][seat]
    if (Math.abs(delta) >= 0.05 && (!found || Math.abs(delta) > Math.abs(found.delta))) {
      found = { index: i, delta }
    }
  }
  return found
}
