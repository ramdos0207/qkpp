import type { MoveRecord } from '../rules/types'

export function replayPath(id: string, index: number, hidden = false, key = '') {
  return '/replay/' + id + '/' + index + (hidden ? '/hand' : '') + (key ? '/' + key : '')
}

export type MoveFilter = 'all' | 'play' | 'flag' | 'effect' | 'out'

/** Move N happened at position N-1. Seeking to a move should show what the
 * player had to work with, not the position after the decision. */
export function positions(
  log: MoveRecord[],
  seat: number,
  filter: MoveFilter,
  flagged: Set<number>,
) {
  const result: number[] = []
  for (let i = 0; i < log.length; i++) {
    const m = log[i]
    if (seat >= 0 && m.seat !== seat) continue
    if (filter === 'play' && m.action.type !== 'play') continue
    if (filter === 'flag' && !flagged.has(i)) continue
    if (filter === 'effect' && !m.clear && !(i && m.revolution !== log[i - 1].revolution)) continue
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
