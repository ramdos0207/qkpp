import type { Active } from '../play/api'
import { beatsField } from '../play/draft'
import { localTable } from '../play/local'
import { factorText } from '../rules/expression'
import { hasRule, preset, type Action, type MoveRecord, type View } from '../rules/types'
import { declared } from './board'
import { compute, type Verification } from './compute'
import { digits, formula, sequence } from './notation'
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
    singleJokers: 0,
    noDraw: false,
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
  opts: { factors: boolean; draw: boolean; drew: boolean },
): Active {
  const view = layout([Array.from(cards)])
  const settings = preset()
  settings.factors = opts.factors
  view.noDraw = !opts.draw
  if (field)
    view.field = {
      seat: 0,
      cards: Array.from(field),
      value: digits(field),
      stair: false,
      jokers: [],
    }
  view.remaining = opts.draw && !opts.drew ? 1 : 0
  view.drew = opts.drew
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
  return localTable(view, settings, ['あなた'], '遊び方')
}

export async function checkLessonPlay(room: Active, action: Action) {
  const { field, revolution } = room.view
  const { settings } = room.config
  const cards = sequence(action.cards ?? [])
  if (field && cards.length !== field.cards.length) {
    const side = action.factors?.length ? '左辺の札' : '選んだ札'
    return {
      error: `${side}は${cards.length}枚です。場と同じ${field.cards.length}枚で返してください。`,
    }
  }

  const terms = factorText(action.factors, sequence)
  const play = cards + (terms ? '=' + terms : '')
  const input = digits(declared(play, action.jokers ?? []).expression)
  const number = input.split('=')[0]
  if (field && !beatsField(number, field.value, revolution)) {
    const order = revolution ? '小さい' : '大きい'
    const target = settings.factors ? '数' : '素数'
    return {
      error: `${number}では返せません。場の${field.value}より${order}${target}を出す必要があります。`,
    }
  }

  const special =
    (settings.cut57 && number === '57') || (settings.revolution1729 && number === '1729')
  if (terms) {
    const check = await compute<Verification>({ op: 'check', input })
    if (check.invalid.length)
      return {
        error: `${check.invalid.join('、')}は素数ではありません。因数には素数を使ってください。`,
      }
    if (check.product !== number)
      return {
        error: `右辺の積は${check.product}です。左辺の${number}と同じになるようにしてください。`,
      }
    if (!check.valid)
      return { error: `${number}は素数です。合成数出しでは左辺に合成数を使ってください。` }
  } else if (!special) {
    if (number === '1')
      return { error: '1は素数でも合成数でもありません。2以上の数を作ってください。' }
    const { prime, factors } = await compute({ op: 'number', input })
    if (!prime) {
      const divisor = factors?.[0]
      const reason = divisor ? `${divisor}で割り切れます。` : ''
      const help = settings.factors
        ? '合成数を出すには「分解する」で素因数分解の式を付けます。'
        : ''
      return { error: `${number}は素数ではありません。${reason}${help}` }
    }
  }
  return { number, text: formula(input) }
}

export function raceRoom(run: Run, moves: MoveRecord[]) {
  const view = layout([run.hand])
  view.remaining = run.remaining
  view.log = moves
  view.finished = !run.hand.length
  if (view.finished) view.rank = [0]
  return localTable(view, preset(), ['あなた'], 'タイムアタック')
}
