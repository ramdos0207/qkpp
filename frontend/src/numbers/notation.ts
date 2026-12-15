import type { Action, Factor } from '../rules/types'

export const ranks = 'A23456789TJQKX'
export function normalize(input: string) {
  return input
    .normalize('NFKC')
    .toUpperCase()
    .replace(/[\s·・]/g, '')
    .replaceAll('×', '*')
}

export function digits(text: string) {
  return normalize(text).replace(/[ATJQK]/g, (c) => String(ranks.indexOf(c) + 1))
}

export function label(rank: string, numeric: boolean) {
  return numeric ? digits(rank) : rank
}

export function formula(text: string) {
  return text
    .replaceAll('*', ' × ')
    .replaceAll('=', ' = ')
    .replace(/\^([0-9ATJQK]+)/g, (_, exponent: string) =>
      Array.from(digits(exponent), (n) => '⁰¹²³⁴⁵⁶⁷⁸⁹'[Number(n)]).join(''),
    )
}

export function factors(values: string[]) {
  const powers = new Map<string, number>()
  for (const x of values) powers.set(x, (powers.get(x) ?? 0) + 1)
  return formula(Array.from(powers, ([x, k]) => (k > 1 ? x + '^' + k : x)).join('*'))
}

export function verdict(number: string, prime: boolean) {
  return prime
    ? '素数'
    : number === '1' || number === '0'
      ? '素数でも合成数でもありません'
      : '合成数'
}

export function sequence(cards: string[]) {
  return cards.map((c) => c[0]).join('')
}

export function notation(action: Action): string {
  if (action.type === 'draw') return '引く'
  if (action.type === 'pass') return 'パス'
  const part = (f: Factor) =>
    sequence(f.cards) + (f.exponent.length ? '^' + sequence(f.exponent) : '')
  const text =
    sequence(action.cards || []) +
    (action.factors?.length ? '=' + action.factors.map(part).join('*') : '')
  return formula(text) + (action.jokers?.length ? '（X = ' + action.jokers.join('、') + '）' : '')
}

export function cardsFromText(text: string): string[] {
  const raw = normalize(text).replaceAll('1', 'A')
  if (!/^[A2-9TJQKX]*$/.test(raw))
    throw new Error('札を読めません。A・2〜9・T・J・Q・K・X を使ってください。')
  return Array.from(raw)
}

/** Keep duplicate cards distinct by consuming the next matching selected card. */
export function playAction(text: string, selected: string[], jokers: number[]): Action {
  const invalid = '式を読めません。札だけか、6=2*3 の形にしてください。'
  const input = normalize(text).replaceAll('1', 'A')
  if (
    !/^[A2-9TJQKX]+(?:=[A2-9TJQKX]+(?:\^[A2-9TJQKX]+)?(?:\*[A2-9TJQKX]+(?:\^[A2-9TJQKX]+)?)*)?$/.test(
      input,
    )
  ) {
    throw new Error(invalid)
  }
  const rest = [...selected]
  const read = (part = '') =>
    Array.from(part, (c) => {
      const i = rest.findIndex((card) => card[0] === c)
      if (i < 0) throw new Error('手札にない札です。使う札を選び直してください。')
      return rest.splice(i, 1)[0]
    })
  const [left, right] = input.split('=')
  const cards = read(left)
  const factors =
    right?.split('*').map((term) => {
      const [p, e] = term.split('^')
      return { cards: read(p), exponent: read(e) }
    }) ?? []
  const count = input === 'X' ? 0 : input.split('X').length - 1
  if (count !== jokers.length || jokers.some((x) => x < 0 || x > 13 || !Number.isInteger(x))) {
    throw new Error('ジョーカーの値が未指定です。0〜13を選んでください。')
  }
  return { type: 'play', cards, factors, jokers }
}
