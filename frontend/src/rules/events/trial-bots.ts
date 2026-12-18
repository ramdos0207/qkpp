import { parse } from 'smol-toml'
import type { EventView, Project } from './types'

export type TrialSeat = { kind: 'human' | 'current' | 'reference'; level: number }
export type SeriesPlan = { seats: TrialSeat[]; seed: number; deals: number; limit: number }
export type GameResult = {
  seed: number
  rotation: number
  moves: number
  // Ordered by entrant, regardless of which physical seat they played.
  ranks: number[]
}

export function strategy(project: Project) {
  try {
    const bot = parse(project.toml).bot as { source?: string } | undefined
    if (bot?.source && typeof project.sources[bot.source] === 'string')
      return project.sources[bot.source]
  } catch {
    // The editor reports incomplete TOML when the user builds the project.
  }
  return ''
}

export function botOptions(seat: TrialSeat, botsOnly: boolean) {
  return {
    level: seat.kind === 'human' ? 3 : seat.level,
    reference: seat.kind === 'reference',
    botsOnly,
  }
}

export type SeriesState = Pick<EventView, 'revision' | 'turn' | 'ranks'>

export async function playSeries(
  run: (op: string, args: object) => Promise<SeriesState>,
  initial: SeriesState,
  plan: SeriesPlan,
  progress: (message: { game?: GameResult; moves?: number }) => void,
) {
  const { seats, deals, limit } = plan
  const n = seats.length
  for (let deal = 0; deal < deals; deal++) {
    const seed = plan.seed + deal
    for (let rotation = 0; rotation < n; rotation++) {
      let state = deal || rotation ? await run('events.restart', { seed, batch: true }) : initial
      while (!state.ranks.length && state.revision < limit) {
        const player = (state.turn + n - rotation) % n
        try {
          state = await run('events.bot', {
            seed,
            batch: true,
            revision: state.revision,
            ...botOptions(seats[player], true),
          })
        } catch (e) {
          throw Error(
            `配札番号${seed}・席${state.turn + 1}（bot${player + 1}）・${state.revision + 1}手目　${(e as Error).message}`,
          )
        }
        if (state.revision % 4 === 0) progress({ moves: state.revision })
      }
      const ranks = state.ranks.map((_, i) => state.ranks[(i + rotation) % n])
      progress({ game: { seed, rotation, moves: state.revision, ranks } })
    }
  }
}

export function summarize(games: GameResult[], seats: TrialSeat[]) {
  // Never let an unfinished rotation put more first turns in one bot's sample.
  const n = seats.length
  const counted: GameResult[] = []
  const pairs = { first: 0, second: 0, tied: 0 }
  for (let i = 0; i + n <= games.length; i += n) {
    const group = games.slice(i, i + n)
    if (group.some((g) => g.ranks.length !== n)) continue
    counted.push(...group)
    if (n === 2) {
      const lead = group.reduce((sum, g) => sum + g.ranks[1] - g.ranks[0], 0)
      if (lead > 0) pairs.first++
      else if (lead < 0) pairs.second++
      else pairs.tied++
    }
  }
  const count = counted.length
  return {
    count,
    pairs,
    cutoffs: games.filter((g) => !g.ranks.length).length,
    results: seats.map((seat, i) => {
      const wins = counted.filter((g) => g.ranks[i] === 1).length
      const sum = counted.reduce((s, g) => s + g.ranks[i], 0)
      return {
        seat,
        wins,
        rate: count ? ((100 * wins) / count).toFixed(1) + '%' : '—',
        average: count ? (sum / count).toFixed(2) : '—',
      }
    }),
  }
}
