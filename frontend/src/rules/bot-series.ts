import type { Settings, View } from './types'

export type BotSetup = { seats: number; seed: number; level: number }
export type BotView = BotSetup & { length: number; cursor: number }
export type Series = {
  name: string
  settings: Settings
  setup: BotSetup
  games: Outcome[]
  total: number
  cap: number
}
export type Outcome = {
  seed: number
  length: number
  winner: string
  winnerSeat?: number
  plays: number
  passes: number
  draws: number
  penalties: number
  longest: number
  clear: number
  revolution: number
  extra: number
  lead: number
  out: number
  events: string[]
  stop: 'won' | 'passes' | 'limit'
}

export function longestPasses(v: View) {
  let n = 0
  let best = 0
  for (const m of v.log) {
    if (m.action.type === 'pass') best = Math.max(best, ++n)
    else n = 0
  }
  return best
}
export function summarize(view: View, seed: number, stop: Outcome['stop']): Outcome {
  const first = view.rank[0]
  const won = stop === 'won'
  const winner = won ? (view.team ? (first % 2 ? 'B組' : 'A組') : '席' + (first + 1)) : ''
  const plays = view.log.filter((m) => m.action.type === 'play' && !m.penalty)
  return {
    seed,
    winner,
    winnerSeat: won ? first : undefined,
    stop,
    length: view.log.length,
    plays: plays.length,
    passes: view.log.filter((m) => m.action.type === 'pass').length,
    draws: view.log.filter((m) => m.action.type === 'draw').length,
    penalties: view.log.filter((m) => m.penalty).length,
    longest: longestPasses(view),
    clear: view.log.filter((m) => m.clear).length,
    revolution: view.log.filter((m, i) => m.revolution !== (view.log[i - 1]?.revolution ?? false))
      .length,
    extra: plays.reduce((sum, m) => sum + (m.drawCount || 0), 0),
    lead: view.log.filter((m) => m.leadTo != null).length,
    out: view.log.filter((m) => m.out).length,
    // Use the same masked public score for both runs. A differing first
    // turn flags a line to inspect, not proof of which rule caused it.
    events: view.log.map((m) =>
      JSON.stringify([
        m.seat,
        m.text,
        m.value,
        m.penalty,
        m.clear,
        m.revolution,
        m.drawTo,
        m.drawCount,
        m.giveTo,
        m.leadTo,
        m.out,
        m.drawn.length,
      ]),
    ),
  }
}
export function changedAt(a: Outcome, b: Outcome) {
  const n = Math.min(a.length, b.length)
  for (let i = 0; i < n; i++) if (a.events[i] !== b.events[i]) return i
  return a.length === b.length ? -1 : n
}
export function totals(data: Series) {
  const games = data.games
  const ended = games.filter((g) => g.stop === 'won')
  const moves = ended.reduce((n, g) => n + g.length, 0)
  const wins = new Map<string, number>()
  for (const g of ended) wins.set(g.winner, (wins.get(g.winner) || 0) + 1)
  return {
    count: games.length,
    finished: ended.length,
    average: ended.length ? (moves / ended.length).toFixed(1) : '—',
    wins: [...wins].map(([name, total]) => name + ' ' + total + '勝').join('・'),
    total: games.reduce((n, g) => n + g.length, 0),
    penalties: games.reduce((n, g) => n + g.penalties, 0),
    passes: games.reduce((n, g) => n + g.passes, 0),
  }
}
