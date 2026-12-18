import { TrialSession } from '../rules/trial-session'
import { preset, type Review } from '../rules/types'
import type { Analysis, Audience, Reading } from './board'
import { decode, type Entry } from './live-trick'
import { notation } from './notation'
import { mismatch } from './sheet-replay'

export const audiences = {
  players: '競技者向け',
  spectators: '観戦向け',
  analysis: '分析付き',
}

export type LiveOptions = {
  detail: boolean
  auto: boolean
  full: boolean
  later: boolean
  audience: Audience
}

export function readingFor(value: Reading, detail: boolean) {
  return detail ? value : { ...value, detail: '' }
}

// Derive public moves from the action alone. Even the step text can contain
// private penalty cards, and the original line includes a name and draw.
export function publicMoves(log: Entry[]) {
  return log.slice(-3).flatMap((entry) => {
    try {
      const { turn } = decode(entry)
      const move = turn.action.type === 'timeout' ? '時間切れ' : notation(turn.action)
      const suffix = turn.penalty ? '（誤宣言）' : turn.out ? '（上がり）' : ''
      return [entry.seat + 1 + '席　' + move + suffix]
    } catch {
      return []
    }
  })
}

// Replay the confirmed moves using only the recorded draws as the deck.
// Refuse stale or mismatched positions instead of suggesting a move for
// the wrong player. Project neither the trial view nor its private log.
export async function analyze(
  session: TrialSession,
  hands: string[],
  log: Entry[],
  seat: number,
): Promise<Analysis> {
  const steps = log.flatMap((entry) =>
    decode(entry).steps.map((step) => ({ ...step, seat: entry.seat })),
  )
  await session.ask('position', {
    settings: preset(),
    hands: hands.map((h) => Array.from(h)),
    turn: log[0]?.seat ?? seat,
    field: null,
    revolution: false,
    seed: 57,
    deck: steps.flatMap((step) => step.drawn),
  })
  for (let index = 0; index < steps.length; index += 32) {
    await session.ask('replay', {
      index,
      actions: steps.slice(index, index + 32).map((s) => s.action),
    })
  }
  const review = await session.ask<Review>('analyze')
  const { view } = review
  if (
    view.turn !== seat ||
    view.finished ||
    view.log.length !== steps.length ||
    steps.some((step, i) => step.seat !== view.log[i].seat || mismatch(step, view.log[i]))
  )
    throw new Error('配札と記録を確認してください。')
  return {
    rates: review.winRates.map((r) => Math.round(r * 10) / 10),
    moves: review.candidates.slice(0, 3).map((c) => notation(c.action)),
  }
}
