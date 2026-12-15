import { call } from '../app'
import type { Active } from '../play/api'
import type { Action, MoveRecord, Review } from '../rules/types'
import type { Target } from './schedule'

export interface Trial {
  source: Active
  position: Review
  sample: Active
  original: MoveRecord
  actual: number | undefined
}
export interface Attempt {
  action: Action
  after: Review
  played: MoveRecord
  candidate: number
  same: boolean
}

const comparable = (a: Action) =>
  JSON.stringify([
    a.type,
    a.cards ?? [],
    a.jokers ?? [],
    (a.factors ?? []).map((f) => [f.cards, f.exponent]),
  ])
export async function loadQuestion(t: Target, level: number): Promise<Trial> {
  const { id, index, key } = t
  const source = await call<Active>('play.room', { id, key })
  if (source.phase !== 'finished' || !source.view?.log?.[index])
    throw new Error('終局した対局の指定された手を開けません。次の局面を選んでください。')
  const position = await call<Review & { history: number[][] }>('play.review', {
    id,
    key,
    index,
    level,
    history: true,
  })
  const { view } = position
  const player = view.turn
  const original = source.view.log[index]
  if (
    view.finished ||
    player !== original.seat ||
    view.log.length !== index ||
    original.action.type === 'leave'
  )
    throw new Error('この操作は手番の人の着手ではないため、復習を省略できます。')
  const visible =
    position.visibleSeats ??
    (source.config.settings.openHands && !source.config.settings.modules.length
      ? source.players.map((_, i) => i)
      : [player])
  const hands = view.hands.map((h, i) =>
    visible.includes(i) || i === player ? h : h.map(() => '?'),
  )
  const sample: Active = {
    ...source,
    view: { ...view, hands },
    me: player,
    practice: false,
    phase: 'playing',
    timer: undefined,
    paused: false,
    score: undefined,
    result: undefined,
    chat: undefined,
  }
  return { source, position, sample, original, actual: position.history[index + 1]?.[player] }
}

export async function answer(
  t: Target,
  trial: Trial,
  action: Action,
  level: number,
): Promise<Attempt> {
  const { id, index, key } = t
  const after = await call<Review>('play.review', { id, key, index, level, line: [action] })
  const played = after.view.log[index]
  if (!played || played.seat !== trial.position.view.turn)
    throw new Error('回答を確認できません。局面を読み直してください。')
  const query = comparable(played.action)
  return {
    action,
    after,
    played,
    same: query === comparable(trial.original.action),
    candidate: trial.position.candidates.findIndex((c) => comparable(c.action) === query),
  }
}
