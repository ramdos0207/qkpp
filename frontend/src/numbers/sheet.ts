// A score sheet is a sequence of *lines*. D(...) followed by a play on
// the same line represents two separate engine actions. Retain both the
// source line and the offset for opening a position before either action.
// This reader is for local study only. Account records always go through
// the separate math.preview / math.import / math.record server checks.
import { draft, readPlay } from '../play/draft'
import type { Position } from '../play/api'
import { preset, type Action, type Preset } from '../rules/types'
import { normalize } from './notation'

export type Step = {
  line: number
  seat: number
  action: Action
  value: string
  text: string
  penalty: boolean
  drawn: string[]
  out: boolean
}
export type Person = { name: string; hand: string; out: boolean }
export type Score = { people: Person[]; steps: Step[]; deck: string }
type Source = Pick<Step, 'line' | 'seat'>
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

function append(score: Score, source: Source, body: string) {
  const { people, steps } = score
  const person = people[source.seat]
  if (!body) throw new Error('手の内容がありません。名前の後に出した札かパスを指定してください。')
  if (body.startsWith('(') && body.endsWith(')')) {
    if (steps.length) throw new Error('配札の行は最初の手より前に移してください。')
    if (body === '()') return // Seat only. No initial deal was recorded.
    if (person.hand) throw new Error('同じ名前の配札があります。席の名前を区別してください。')
    person.hand = cards(body.slice(1, -1)).join('')
    return
  }
  if (body === '#') {
    const last = steps.at(-1)
    if (
      !last ||
      last.seat !== source.seat ||
      last.action.type !== 'play' ||
      last.out ||
      last.penalty
    )
      throw new Error('上がった手の末尾に#を付けてください。')
    last.out = person.out = true
    last.text += '#'
    return
  }
  const blank = { ...source, out: false, drawn: [] as string[], penalty: false, value: '' }
  const draw = body.match(/^D\(([^)]*)\)/)
  if (draw) {
    const drawn = cards(draw[1], false, 1)
    steps.push({ ...blank, text: draw[0], action: { type: 'draw' }, drawn })
    body = body.slice(draw[0].length)
    if (!body) return
  }
  if (['%', '%TIMEOUT', '%LEAVE'].includes(body)) {
    const type = body === '%' ? 'pass' : body === '%TIMEOUT' ? 'timeout' : 'leave'
    steps.push({ ...blank, text: body, action: { type } })
    return
  }
  const extra = body.match(/^([GS])\(([^)]*)\)$/)
  if (extra) {
    const type = extra[1] === 'G' ? 'give' : 'discard'
    steps.push({ ...blank, text: body, action: { type, cards: cards(extra[2], false, 1) } })
    return
  }
  const out = body.endsWith('#')
  const penalty = body.match(/,P\(([^)]*)\)/)
  const drawn = penalty ? cards(penalty[1], true) : []
  if (out && penalty) throw new Error('誤宣言と上がりが重なっています。Pと#を確認してください。')
  const text = body.replace(/#$/, '').replace(/,P\([^)]*\)/, '')
  const left = text.split('|')[0]
  if (!/^[A1-9TJQKX=*^]+$/.test(left) || left.length > 192)
    throw new Error('出した札を確認してください。式の例は6=2*3、Xの値はX7|X=5です。')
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
    ...source,
    action: move.action,
    value: left === 'X' ? 'X' : move.decimal,
    text: body,
    out,
    penalty: !!penalty,
    drawn,
  })
  if (out) person.out = true
}

export function readScore(text: string, names: string[] = []): Score {
  const rows = text.trimEnd().split('\n')
  if (rows.length > 512 || new TextEncoder().encode(text).length > 32768)
    throw new Error('数譜は512行、32KB以内にしてください。')
  const people = Array.from(new Set(names.map((v) => v.trim()).filter(Boolean)), (name) => ({
    name,
    hand: '',
    out: false,
  }))
  const score: Score = { people, steps: [], deck: '' }
  for (const [i, raw] of rows.entries()) {
    if (!raw.trim()) continue
    const line = i + 1
    const split = raw.search(/[:：]/)
    const name = raw.slice(0, split).trim()
    if (split < 1 || !name || Array.from(name).length > 40)
      throw new Error(line + '行目　「名前:内容」の形に直してください。名前は40文字以内です。')
    let seat = score.people.findIndex((p) => p.name === name)
    if (seat < 0) seat = score.people.push({ name, hand: '', out: false }) - 1
    try {
      append(score, { line, seat }, normalize(raw.slice(split + 1)))
    } catch (e) {
      throw new Error(line + '行目　' + (e as Error).message)
    }
  }
  if (!score.steps.length)
    throw new Error('数譜に手がありません。出した札やパスを記録してください。')
  score.deck = score.steps.flatMap((s) => s.drawn).join('')
  return score
}

function spent(action: Action) {
  return [
    ...(action.cards || []),
    ...(action.factors || []).flatMap((f) => [...f.cards, ...f.exponent]),
  ]
}

// Reverse a *complete* public log using the remaining cards. Restore both
// sides of a correct equation, keep the cards on a penalty, and undo every
// draw in order. No random cards, assumed number of decks, or hidden hands.
export function recoverHand(score: Score, seat: number, remaining: string) {
  const person = score.people[seat]
  const hand = cards(remaining, true)
  if (!hand.length && !person.out)
    throw new Error(
      '最後に残った札を入力してください。上がったら数譜の手の末尾に#を付けてください。',
    )
  if (hand.length && person.out) throw new Error('上がった席には残りの札を入れないでください。')
  for (let i = score.steps.length - 1; i >= 0; --i) {
    const s = score.steps[i]
    if (s.action.type === 'give')
      throw new Error('渡した相手が不明です。最初の手札を直接入力してください。')
    if (s.seat !== seat) continue
    if (!s.penalty) hand.push(...spent(s.action))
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
