import type { Active } from '../play/api'
import { localTable } from '../play/local'
import { hasRule, preset, type MoveRecord, type View } from '../rules/types'
import { digits } from './notation'
import type { Attempt, Run } from './learn'

function layout(hands: string[][]): View {
  return {
    hands,
    log: [],
    turn: 0,
    passed: [],
    rank: [],
    left: [],
    remaining: 0,
    drew: false,
    field: null,
    revolution: false,
    finished: false,
    team: false,
    reverse: false,
  }
}

export function puzzleRoom(attempt: Attempt) {
  const view = layout(attempt.hands)
  const settings = preset(attempt.puzzle.preset)
  view.noDraw = !hasRule(settings, 'draw')
  view.remaining =
    attempt.deck.length +
    (hasRule(settings, 'refill') && settings.refill !== 'none' ? attempt.discard.length : 0)
  view.log = attempt.log
  view.revolution = attempt.revolution
  view.field = attempt.field
  view.drew = attempt.drew
  view.finished = attempt.finished
  if (view.finished) view.rank = attempt.won ? [0, 1] : [1, 0]
  return localTable(view, settings, ['あなた', 'CPU'], attempt.puzzle.title)
}

export function soloRoom(
  cards: string,
  field: string,
  opts: { factors: boolean; revolution?: boolean; draw?: boolean; drew?: boolean },
): Active {
  const view = layout([Array.from(cards)])
  const settings = preset()
  settings.factors = opts.factors
  view.noDraw = !opts.draw
  view.revolution = !!opts.revolution
  if (field)
    view.field = {
      seat: 0,
      cards: Array.from(field),
      value: digits(field),
      stair: false,
      jokers: [],
    }
  view.remaining = opts.draw && !opts.drew ? 1 : 0
  view.drew = !!opts.drew
  if (view.drew)
    view.log = [
      {
        action: { type: 'draw' },
        seat: 0,
        drawn: [cards.slice(-1)],
        text: 'D(' + cards.slice(-1) + ')',
        clear: false,
        revolution: false,
        penalty: false,
        out: false,
        value: '',
      },
    ]
  return localTable(view, settings, ['あなた'], '手札の練習')
}

export function raceRoom(run: Run, moves: MoveRecord[]) {
  const view = layout([run.hand])
  view.remaining = run.remaining
  view.log = moves
  view.finished = !run.hand.length
  if (view.finished) view.rank = [0]
  return localTable(view, preset(), ['あなた'], 'タイムアタック')
}
