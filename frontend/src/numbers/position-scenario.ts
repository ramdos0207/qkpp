import type { Scenario } from '../rules/samples'
import type { Position } from '../play/api'
import type { Action, MoveRecord, View } from '../rules/types'
import type { PositionLab } from './position-lab'

// Preserve the actual suit and joker order in the rule editor's input
// language. Display notation, especially a superscript, is not reversible.
export function declaration(play: Action) {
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

// Collect contexts in one forward pass. Advancing through *all* earlier
// actions, including draws and passes, preserves revolution and the field.
// The comparison screen consumes isolated declarations, not a move list.
export async function extractExamples(
  lab: PositionLab,
  setup: Position,
  log: MoveRecord[],
  indexes: number[],
  progress: (n: number) => void,
): Promise<Scenario[]> {
  const wanted = new Set(indexes)
  const last = Math.max(...indexes)
  if (!wanted.size || wanted.size > 12 || Math.min(...indexes) < 0 || last >= log.length)
    throw new Error('比較する手を1〜12件選んでください。')
  let { view } = await lab.start(setup)
  const results: Scenario[] = []
  for (let i = 0; i <= last; i++) {
    if (log[i].seat !== view.turn || view.finished)
      throw new Error(i + 1 + '手目の手番が変わりました。検討中の手順を確認してください。')
    if (wanted.has(i)) results.push(example(view, log[i]))
    if (i === last) break
    const next = await lab.ask<{ view: View }>('action', { index: i, action: log[i].action })
    view = next.view
    progress(i + 1)
  }
  return results
}
