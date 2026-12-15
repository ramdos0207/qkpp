import { canSeparate, numeric, type Declared, type Token } from './draft'

export type Boundary = '' | '=' | '*' | '^'
export type Selection = { tokens: Token[]; declared: Declared }

// A position is always a physical card id, even when several cards have the
// same rank and suit. Arithmetic symbols occupy the gaps between those ids.
export function boundary(tokens: Token[], card: number): Boundary {
  const slot = tokens.indexOf(card)
  const token = slot < 0 ? undefined : tokens[slot + 1]
  return typeof token === 'string' ? token : ''
}

/** Changing a gap can invalidate a later exponent, e.g. joining two powers.
 * Keep the rest of the expression untouched and disable that edit instead.
 * A trailing operator is allowed while selecting an operand. */
export function setBoundary(tokens: Token[], card: number, symbol: Boundary) {
  const slot = tokens.indexOf(card)
  if (slot < 0) return
  const next = [...tokens]
  next.splice(slot + 1, boundary(tokens, card) ? 1 : 0, ...(symbol ? [symbol] : []))
  const before: Token[] = []
  for (const token of next) {
    if (!numeric(token) && !canSeparate(before, token)) return
    before.push(token)
  }
  return next
}

/** Insert after the marked card. At the last card, continue a pending factor
 * or exponent rather than extending the number preceding its operator. */
export function insertAfter(tokens: Token[], card: number, additions: number[]): Token[] {
  const index = tokens.indexOf(card)
  if (index < 0 || (index === tokens.length - 2 && boundary(tokens, card))) {
    return [...tokens, ...additions]
  }
  return [...tokens.slice(0, index + 1), ...additions, ...tokens.slice(index + 1)]
}

export function exchange(tokens: Token[], a: number, b: number) {
  return tokens.map((token) => (token === a ? b : token === b ? a : token))
}

// Reverse only one number. Never exchange the left side with a factor or
// turn the cards of an exponent into a different factor.
export function reverseNumber(tokens: Token[], card: number) {
  let left = tokens.indexOf(card)
  if (left < 0) return
  let right = left
  while (left > 0 && numeric(tokens[left - 1])) left--
  while (right + 1 < tokens.length && numeric(tokens[right + 1])) right++
  if (left === right) return
  return [
    ...tokens.slice(0, left),
    ...tokens.slice(left, right + 1).reverse(),
    ...tokens.slice(right + 1),
  ]
}
