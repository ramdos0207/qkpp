import { playedCards } from '../rules/expression'
import { draft, readPlay } from '../play/draft'
import type { Position } from '../play/api'
import { preset, type Action, type Preset } from '../rules/types'
import { normalize } from './notation'

export type Step = {
  seat: number
  action: Action
  value: string
  text: string
  penalty: boolean
  drawn: string[]
  out: boolean
}
export type Person = { name: string; hand: string; out: boolean }
export type Score = { people: Person[]; steps: (Step & { line: number })[]; deck: string }
const allowed = /^[A2-9TJQKX]+$/

function ranks(text: string) {
  return normalize(text).replaceAll('1', 'A')
}

function cards(text: string, empty = false, limit = 128) {
  const value = ranks(text)
  if (empty && !value) return []
  if (!allowed.test(value)) throw new Error('札をA・2〜9・T・J・Q・K・Xで入力してください。')
  if (value.length > limit) throw new Error('札は' + limit + '枚以内で入力してください。')
  return Array.from(value)
}

// A draw followed by a play on the same turn represents two engine actions.
export function readTurn(seat: number, body: string): Step[] {
  const steps: Step[] = []
  const blank = { seat, out: false, drawn: [] as string[], penalty: false, value: '' }
  const draw = body.match(/^D\(([^)]*)\)/)
  if (draw) {
    const drawn = cards(draw[1], false, 1)
    steps.push({ ...blank, text: draw[0], action: { type: 'draw' }, drawn })
    body = body.slice(draw[0].length)
  }
  if (body === '%' || body === '%TIMEOUT') {
    const type = body === '%' ? 'pass' : 'timeout'
    steps.push({ ...blank, text: body, action: { type } })
    return steps
  }
  const out = body.endsWith('#')
  const penalty = body.match(/,P\(([^)]*)\)/)
  const drawn = penalty ? cards(penalty[1], true) : []
  if (out && penalty)
    throw new Error('誤宣言と上がりが重なっています。この手の記録を確認してください。')
  const text = body.replace(/#$/, '').replace(/,P\([^)]*\)/, '')
  const left = text.split('|')[0]
  if (!/^[A1-9TJQKX=*^]+$/.test(left) || left.length > 192)
    throw new Error('出した札を読み取れません。式とジョーカーの宣言を確認してください。')
  const used = cards(left.replace(/[=*^]/g, ''))
  const selection = readPlay(
    text,
    used,
    used.map((_, i) => i),
    true,
    false,
  )
  const move = draft(selection.tokens, used, selection.declared, 10, false)
  if (!move.complete) throw new Error('数の先頭の0、Xの値と式を確認してください。')
  steps.push({
    seat,
    action: move.action,
    value: left === 'X' ? 'X' : move.decimal,
    text: body,
    out,
    penalty: !!penalty,
    drawn,
  })
  return steps
}

// Reverse a *complete* public log using the remaining cards. Restore both
// sides of a correct equation, keep the cards on a penalty, and undo every
// draw in order. No random cards, assumed number of decks, or hidden hands.
export function recoverHand(score: Score, seat: number, remaining: string) {
  const person = score.people[seat]
  const hand = cards(remaining, true)
  if (!hand.length && !person.out) throw new Error('最後に残った札を入力してください。')
  if (hand.length && person.out) throw new Error('上がった席には残りの札を入れないでください。')
  for (let i = score.steps.length - 1; i >= 0; --i) {
    const s = score.steps[i]
    if (s.seat !== seat) continue
    if (!s.penalty) hand.push(...playedCards(s.action))
    for (const card of s.drawn) {
      const index = hand.indexOf(card)
      if (index < 0)
        throw new Error(
          s.line + '行目で引いた' + card + 'が見つかりません。残った札と数譜を確認してください。',
        )
      hand.splice(index, 1)
    }
  }
  if (hand.length < 1 || hand.length > 128)
    throw new Error(
      '配札が' + hand.length + '枚になりました。引いた札と残った札を確認してください。',
    )
  return hand
}

export type HandInput = { from: 'start' | 'end'; text: string }
export type ScorePreset = Exclude<Preset, 'classic'>
export function defaultHands(score: Score): HandInput[] {
  return score.people.map((p) => ({ from: p.hand ? 'start' : 'end', text: p.hand }))
}
export function initialHand(score: Score, seat: number, input: HandInput) {
  return input.from === 'end' ? recoverHand(score, seat, input.text) : cards(input.text)
}
export function placement(
  score: Score,
  hands: HandInput[],
  deck: string,
  rules: ScorePreset,
): Position {
  if (score.people.length < 2 || score.people.length > 16 || hands.length !== score.people.length)
    throw new Error('卓での検討には2〜16人分の配札が必要です。')
  let pile: string[]
  try {
    pile = cards(deck, true, 1024)
  } catch (e) {
    throw new Error('山札　' + (e as Error).message)
  }
  return {
    hands: hands.map((value, seat) => {
      try {
        return initialHand(score, seat, value)
      } catch (e) {
        throw new Error(score.people[seat].name + '　' + (e as Error).message)
      }
    }),
    turn: score.steps[0].seat,
    field: null,
    deck: pile,
    settings: preset(rules),
    revolution: false,
  }
}

// Export a separate copy with the supplied deal in seat order. Keep the
// original move notation so correcting a deal never rewrites a declaration.
export function withDeal(text: string, score: Score, setup: Position) {
  const deal = score.people.map((p, i) => p.name + ':(' + setup.hands[i].join('') + ')')
  const first = score.steps[0].line - 1
  return [...deal, ...text.split('\n').slice(first)].join('\n')
}
