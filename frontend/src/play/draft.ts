import type { Preferences } from '../app'
import { factorLevels } from '../rules/expression'
import type { Action, DrawEffect, Factor, MoveRecord, View } from '../rules/types'

// Index by physical position in the server hand. Distinct cards may have the
// same rank AND suit when more than one deck is in play.
export type Token = number | '=' | '*' | '^'
export type Declared = Record<number, number>
export const ranks = '0A23456789TJQKX'
export const suits = 'shdc'
export const cardSymbol = (card: string) => card.replace(/[shdc]$/, '')
export const suitMarks = '♠♥♦♣'
export const numeric = (t: Token): t is number => typeof t === 'number'

export function sorted(
  hand: string[],
  mode: Preferences['sort'],
  manual: number[],
  classic = false,
) {
  const indices = hand.map((_, i) => i)
  const weight = (i: number) => {
    const rank = /^\d+$/.test(hand[i]) ? Number(hand[i]) : ranks.indexOf(hand[i][0])
    const value = classic && rank < 3 ? rank + 13 : classic && rank === 14 ? 16 : rank
    const suit = suits.indexOf(hand[i][1])
    if (mode === 'suit') return (suit < 0 ? 4 : suit) * 20 + value
    return (mode === 'desc' ? -1 : 1) * 20 * value + suit
  }
  if (mode === 'manual')
    return [...manual.filter((i) => i < hand.length), ...indices.filter((i) => !manual.includes(i))]
  return indices.sort((i, j) => weight(i) - weight(j))
}

export function canSeparate(tokens: Token[], op: Exclude<Token, number>) {
  if (!tokens.length || !numeric(tokens[tokens.length - 1])) return false
  const eq = tokens.indexOf('=')
  if (op === '=') return eq < 0
  if (eq < 0) return false
  if (op === '^') {
    const start = Math.max(eq, tokens.lastIndexOf('*'))
    return tokens.slice(start + 1).filter((t) => t === '^').length < 3
  }
  return true
}

export function draft(
  tokens: Token[],
  hand: string[],
  declared: Declared,
  base: number,
  classic: boolean,
) {
  let text = ''
  let decimal = 0n
  let complete = true
  const cards: string[] = []
  const jokers: number[] = []
  const factors: Factor[] = []
  const needs: number[] = []
  let target = cards
  let leadingZero = false
  for (const t of tokens) {
    if (!numeric(t)) {
      text += t
      if (t === '^') {
        const factor = factors.at(-1)
        if (!factor || !target.length || (factor.tower?.length ?? 0) >= 2) {
          complete = false
          continue
        }
        if (!factor.exponent.length) target = factor.exponent
        else {
          target = []
          factor.tower ??= []
          factor.tower.push(target)
        }
      } else {
        target = []
        factors.push({ cards: target, exponent: [] })
      }
      continue
    }
    const card = hand[t]
    if (!card) {
      complete = false
      continue
    }
    target.push(card)
    if (classic || (tokens.length === 1 && card === 'X')) {
      text += card[0]
      continue
    }
    const joker = card === 'X'
    if (joker) needs.push(t)
    const rank = joker ? declared[t] : ranks.indexOf(card[0])
    if (rank === undefined) {
      text += '?'
      complete = false
      continue
    }
    if (rank === 0 && target.length === 1) leadingZero = true
    if (joker) jokers.push(rank)
    const repr = rank.toString(base).toUpperCase()
    text += repr
    if (target === cards) decimal = decimal * BigInt(base) ** BigInt(repr.length) + BigInt(rank)
  }
  complete =
    complete &&
    cards.length > 0 &&
    numeric(tokens[tokens.length - 1]) &&
    !leadingZero &&
    factors.every((f) => f.cards.length)
  const action: Action = { type: 'play', cards, jokers, factors }
  return {
    text,
    decimal: String(decimal),
    complete,
    action,
    needs,
    leadingZero,
    count: cards.length,
  }
}

// Preserve the distinction between withdrawing a card and deleting a separator.
// Removing the last digit of a factor cannot leave a malformed expression.
export function without(tokens: Token[], index: number) {
  const remaining = tokens.filter((t) => t !== index)
  const result: Token[] = []
  for (const t of remaining) {
    if (numeric(t) || canSeparate(result, t)) result.push(t)
  }
  return result
}

export function renderBase(value: string, base: number) {
  return !value || value === 'X' || base === 10 ? value : BigInt(value).toString(base).toUpperCase()
}

// Only compare the two visible values. Whether a declaration is prime or its
// factorization is correct must remain a server decision after submission.
export function beatsField(value: string, field: string, revolution: boolean) {
  if (value === 'X') return true
  if (field === 'X') return false
  return revolution ? BigInt(value) < BigInt(field) : BigInt(value) > BigInt(field)
}
export function clockText(ms: number) {
  const s = Math.max(0, Math.ceil(ms / 1000))
  const pad = (n: number) => ('0' + n).slice(-2)
  const hours = Math.floor(s / 3600)
  return (
    (hours >= 24 ? Math.floor(hours / 24) + '日 ' : '') +
    (hours ? pad(hours % 24) + ':' : '') +
    pad(Math.floor(s / 60) % 60) +
    ':' +
    pad(s % 60)
  )
}

export function disqualified(view: View, index: number) {
  return view.log.some((m) => m.seat === index && m.disqualified)
}

export function activeSeat(view: View, index: number) {
  return !view.left.includes(index) && !view.rank.includes(index) && !disqualified(view, index)
}

export function status(view: View, index: number) {
  const place = view.rank.indexOf(index)
  if (disqualified(view, index)) return '失格'
  if (view.left.includes(index)) return '退出'
  if (place >= 0) return (view.team ? Math.floor(place / 2) : place) + 1 + '位'
  if (view.turn === index) return '手番'
  if (view.passed.includes(index)) return 'パス'
  return ''
}
// A practice position may start with revolution already active. Its log
// alone cannot tell us that the first play switched the order.
export function changesOrder(log: MoveRecord[], index: number, practice = false) {
  const move = log[index]
  if (!move || move.penalty || move.action.type !== 'play') return false
  return index === 0 ? !practice && move.revolution : move.revolution !== log[index - 1].revolution
}
type Names = readonly { name: string }[]
function seatName(seat: number, players?: Names) {
  const name = players?.[seat]?.name
  return seat + 1 + '席' + (name ? '（' + name + '）' : '')
}

// An additional draw is part of the accepted play. It has no separate
// score-sheet token or public list of drawn cards, even after the game.
export function extraDrawLabel(m: DrawEffect, players?: Names) {
  if (m.drawTo == null) return ''
  const count = m.drawCount ?? 0
  const requested = m.drawRequested ?? count
  const shortage = count < requested ? '（指定' + requested + '枚・山札不足）' : ''
  return seatName(m.drawTo, players) + 'に追加ドロー' + count + '枚' + shortage
}

export function eventLabel(m: MoveRecord, players?: Names) {
  const label = actionLabel(m, players)
  if (m.leadTo == null) return label
  return [label, '次の場は' + seatName(m.leadTo, players) + 'から'].filter(Boolean).join('・')
}

function actionLabel(m: MoveRecord, players?: Names) {
  switch (m.action.type) {
    case 'leave':
      return '途中退出'
    case 'pass':
      return 'パス'
    case 'timeout':
      return '時間切れ'
    case 'draw':
      return '1枚ドロー'
    case 'give': {
      if (m.giveTo == null) return '次の人に渡す'
      return seatName(m.giveTo, players) + 'に渡す'
    }
    case 'discard':
      return '捨てる'
    case 'play': {
      if (m.disqualified) return 'Xの1枚出しが3回続いたため失格'
      if (m.penalty) return m.drawn.length ? '誤宣言・' + m.drawn.length + '枚引く' : '誤宣言'
      const parts = []
      if (m.clear) parts.push('場流し')
      if (m.out) parts.push('上がり')
      if (!parts.length && m.action.factors?.length) parts.push('合成数出し')
      if (m.drawTo != null) parts.push(extraDrawLabel(m, players))
      return parts.join('・')
    }
  }
}

// Turn a candidate back into a user-editable selection. Never submit it
// directly: the user can change any declaration before committing a play.
export function compose(hand: string[], action: Action) {
  const tokens: Token[] = []
  const declared: Declared = {}
  let x = 0
  function add(cards: string[]) {
    for (const card of cards) {
      const index = hand.findIndex((c, i) => c === card && !tokens.includes(i))
      if (index < 0) throw new Error('手札が変わりました。候補を調べ直してください。')
      tokens.push(index)
      if (card === 'X' && action.jokers?.length) declared[index] = action.jokers[x++]
    }
  }
  add(action.cards ?? [])
  for (const [i, factor] of (action.factors ?? []).entries()) {
    tokens.push(i === 0 ? '=' : '*')
    for (const [level, cards] of factorLevels(factor).entries()) {
      if (level) tokens.push('^')
      add(cards)
    }
  }
  return { tokens, declared }
}

/** Keep a manually grouped hand in the same relative order after playing.
 * Duplicate cards are consumed one at a time. A newly drawn card goes last. */
export function remapOrder(before: string[], order: number[], after: string[]) {
  const next: number[] = []
  const sortedBefore = sorted(before, 'manual', order)
  for (const i of sortedBefore) {
    const j = after.findIndex((value, j) => before[i] === value && !next.includes(j))
    if (j >= 0) next.push(j)
  }
  return sorted(after, 'manual', next)
}

/** Keep a missing declaration explicit if a later X already has a value.
 * Optional suit marks are local to the editor; the exported score has its
 * own rules and never needs this extension. */
export function writePlay(
  tokens: Token[],
  hand: string[],
  declared: Declared,
  classic: boolean,
  withSuits = false,
  numbers = false,
) {
  const play = tokens
    .map((t, i) => {
      if (!numeric(t)) return t
      const [rank, suit] = hand[t] ?? ''
      const mark = withSuits && suit ? suitMarks[suits.indexOf(suit)] : ''
      const space = numbers && i > 0 && numeric(tokens[i - 1]) ? ' ' : ''
      const face = numbers && rank && rank !== 'X' ? String(ranks.indexOf(rank)) : rank
      return space + (face ?? '') + (mark ?? '')
    })
    .join('')
  if (classic || tokens.length === 1) return play
  return play + writeDeclarations(tokens, hand, declared)
}

export function writeDeclarations(tokens: Token[], hand: string[], declared: Declared) {
  const values = tokens
    .filter(numeric)
    .filter((i) => hand[i] === 'X')
    .map((i) => declared[i])
  while (values.length && values.at(-1) === undefined) values.pop()
  return values.map((v) => '|X=' + (v ?? '?')).join('')
}

/** Read a single play in score-sheet notation, without auto-submitting it. */
export function readPlay(
  text: string,
  hand: string[],
  order: number[],
  allowFactors: boolean,
  classic: boolean,
  numbers = false,
) {
  const [raw, ...suffix] = text
    .replace(/[⁰¹²³⁴⁵⁶⁷⁸⁹]+/g, '^$&')
    .normalize('NFKC')
    .toUpperCase()
    .replace(/[\uFE0E\uFE0F]/g, '')
    .replaceAll('×', '*')
    .trim()
    .replace(/#$/, '')
    .split('|')
  const assignments = suffix.map((a) => a.replace(/\s/g, ''))
  // Keep card boundaries explicit. 12 13, 1 2 13 and 1 2 1 3 are different
  // declarations even if they represent the same decimal number.
  const body = (
    numbers
      ? raw
          .replace(/\d+/g, (rank) => {
            if (!/^([1-9]|1[0-3])$/.test(rank))
              throw new Error('数字は1〜13です。12 13 のように札を区切ってください。')
            return ranks[Number(rank)]
          })
          .replace(/[、,]/g, '')
      : raw
  ).replace(/[\s・·]/g, '')
  const tokens: Token[] = []
  const declared: Declared = {}
  const requests: { rank: string; suit: string }[] = []
  for (let n = 0; n < body.length; n++) {
    const s = body[n]
    if (s === '=' || s === '*' || s === '^') {
      if (classic || !allowFactors)
        throw new Error('このルールでは合成数出しを使えません。式を外してください。')
      if (!canSeparate(tokens, s))
        throw new Error('式に誤りがあります。6=2*3 のように指定してください。')
      tokens.push(s)
      continue
    }
    const letter = s === '1' ? 'A' : s === '0' ? 'T' : s
    if (!ranks.includes(letter)) throw new Error('札の文字を読めません。A〜KとXを使ってください。')
    const following = body[n + 1] ?? '?'
    const symbol = suitMarks.indexOf(following)
    const suit =
      symbol >= 0
        ? suits[symbol]
        : suits.includes(following.toLowerCase())
          ? following.toLowerCase()
          : ''
    if (suit && letter === 'X')
      throw new Error('Xにはスートがありません。Xの後の記号を外してください。')
    if (suit) n++
    tokens.push(requests.length)
    requests.push({ rank: letter, suit })
  }
  if (!tokens.length || !numeric(tokens[tokens.length - 1]))
    throw new Error('札が足りません。出す札を最後まで入力してください。')
  // Reserve constrained positions first: 33♥ must succeed even if the first
  // three in hand is a heart. Duplicate cards still have distinct indices.
  const picked: number[] = []
  const used = new Set<number>()
  for (const specified of [true, false]) {
    for (const [slot, { rank, suit }] of requests.entries()) {
      if (!!suit !== specified) continue
      const i = order.find(
        (i) => !used.has(i) && hand[i]?.[0] === rank && (!suit || hand[i][1] === suit),
      )
      if (i === undefined) {
        const mark = suit ? suitMarks[suits.indexOf(suit)] : ''
        const face = numbers && rank !== 'X' ? ranks.indexOf(rank) : rank
        throw new Error('手札の' + face + mark + 'が足りません。札の種類と枚数を確認してください。')
      }
      used.add(i)
      picked[slot] = i
    }
  }
  const jokers = picked.filter((i) => hand[i] === 'X')
  if (assignments.length && (assignments.length > jokers.length || classic || tokens.length === 1))
    throw new Error('Xの枚数と宣言が合いません。不要な指定を外してください。')
  for (const [n, assignment] of assignments.entries()) {
    if (assignment === 'X=?') continue
    const value = assignment.match(/^X=([0-9ATJQK]|1[0-3])$/)?.[1]
    if (!value) throw new Error('宣言を読めません。|X=3 のように0〜13の値を指定してください。')
    declared[jokers[n]] = /^\d+$/.test(value) ? Number(value) : ranks.indexOf(value)
  }
  return { tokens: tokens.map((t) => (numeric(t) ? picked[t] : t)), declared }
}
