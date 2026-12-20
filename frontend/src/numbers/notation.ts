import { factorText } from '../rules/expression'
import type { Action } from '../rules/types'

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
    .replace(/(?:\^[0-9ATJQKX]+)+/g, (power) => {
      // Unicode has only one superscript height. Keep the outer levels
      // explicit so 2^2^3 can never be read as 2^23.
      const levels = power.slice(1).split('^')
      const last = levels.pop()!
      let result = last.includes('X')
        ? '^' + last
        : Array.from(digits(last), (n) => '⁰¹²³⁴⁵⁶⁷⁸⁹'[Number(n)]).join('')
      for (const level of levels.reverse()) result = '^(' + level + result + ')'
      return result
    })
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

/** Each group of three contributes alternately because 1000 ≡ −1 mod 1001. */
export function thousandAndOne(number: string) {
  const blocks = (number.match(/.{1,3}(?=(?:.{3})*$)/g) ?? []).reverse()
  const diff = blocks.reduce((n, block, i) => n + Number(block) * (i % 2 ? -1 : 1), 0)
  const formula = blocks.map((v, i) => (i === 0 ? '' : i % 2 ? ' − ' : ' + ') + v).join('')
  return { diff, formula }
}

/** For n = 1000a + b, 2n = 2001a + (2b − a). */
export function twoThousandAndOne(number: string) {
  const upper = BigInt(number.slice(0, -3) || '0')
  const lower = BigInt(number.slice(-3))
  return { diff: 2n * lower - upper, formula: `${lower} × 2 − ${upper}` }
}

export function sequence(cards: string[]) {
  return cards.map((c) => c[0]).join('')
}

export function notation(action: Action): string {
  if (action.type === 'draw') return '引く'
  if (action.type === 'pass') return 'パス'
  const rhs = factorText(action.factors, sequence)
  const text = sequence(action.cards || []) + (rhs ? '=' + rhs : '')
  return formula(text) + (action.jokers?.length ? '（X = ' + action.jokers.join('、') + '）' : '')
}
