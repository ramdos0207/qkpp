import type { Scenario } from '../rules/samples'
import type { Action, MoveRecord, View } from '../rules/types'

// Preserve the actual suit and joker order in the rule editor's input
// language. Display notation, especially a superscript, is not reversible.
function declaration(play: Action) {
  let text = play.cards?.join('') ?? ''
  if (play.factors?.length)
    text +=
      '=' +
      play.factors
        .map((f) => f.cards.join('') + (f.exponent.length ? '^' + f.exponent.join('') : ''))
        .join('*')
  return text + (play.jokers ?? []).map((n) => '|X=' + n).join('')
}

export function example(view: View, move: Pick<MoveRecord, 'seat' | 'action'>): Scenario {
  if (view.finished || move.seat !== view.turn || move.action.type !== 'play')
    throw new Error('元の手と手番が一致しません。同じ席の手を選んでください。')
  const hand = view.hands[view.turn].length
  if (hand > 128 || view.remaining > 1024)
    throw new Error('ルールの比較は手札128枚、山札1024枚までです。枚数を減らしてください。')
  return {
    play: declaration(move.action),
    field: view.field
      ? declaration({ type: 'play', cards: view.field.cards, jokers: view.field.jokers })
      : '',
    hand,
    all: false,
    revolution: view.revolution,
    drew: view.drew,
    remaining: view.remaining,
    expect: '',
  }
}
