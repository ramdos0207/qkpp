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

/** Changing a gap can invalidate a later operator, e.g. joining two towers.
 * Keep the rest of the expression untouched and disable that edit instead.
 * A trailing operator is allowed while selecting an operand. */
export function setBoundary(tokens: Token[], card: number, symbol: Boundary) {
  const next = [...tokens]
  // Moving the equality sign joins its former neighbours. Keep every other
  // operator; reject a move that would leave a product on the left.
  const equals = next.indexOf('=')
  if (symbol === '=' && equals >= 0 && boundary(tokens, card) !== '=') next.splice(equals, 1)
  const slot = next.indexOf(card)
  if (slot < 0) return
  next.splice(slot + 1, boundary(tokens, card) ? 1 : 0, ...(symbol ? [symbol] : []))
  const before: Token[] = []
  for (const token of next) {
    if (!numeric(token) && !canSeparate(before, token)) return
    before.push(token)
  }
  return next
}

/** Treat a factor and its exponent as one editable unit. */
export function factorEdits(tokens: Token[], card: number) {
  const eq = tokens.indexOf('=')
  if (eq < 0 || tokens.indexOf(card) <= eq) return
  const parts: Token[][] = [[]]
  for (const token of tokens.slice(eq + 1)) {
    if (token === '*') parts.push([])
    else parts.at(-1)!.push(token)
  }
  if (parts.some((group) => !group.length || !numeric(group[group.length - 1]))) return
  const position = parts.findIndex((group) => group.includes(card))
  if (position < 0) return
  function edit(offset: number) {
    const groups = [...parts]
    const target = position + offset
    if (target < 0 || target >= groups.length) return
    const [selected] = groups.splice(position, 1)
    if (offset !== 0) groups.splice(target, 0, selected)
    const result = tokens.slice(0, eq)
    for (const [i, group] of groups.entries()) result.push(i ? '*' : '=', ...group)
    return result
  }
  return { position, count: parts.length, earlier: edit(-1), later: edit(1), remove: edit(0) }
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
