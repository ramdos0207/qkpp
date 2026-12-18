import { factorLevels } from '../rules/expression'
import type { MoveRecord } from '../rules/types'
import { arrangeHand } from './arrange'
import { parseShape, square, withHole } from './families'
import { digits, sequence } from './notation'
import { practiceToken } from './practice'

export type Declaration = Pick<MoveRecord, 'action' | 'value'>
export type Piece = {
  label: string
  cards: string
  number: string
  token: string
  values: number[]
  arrange: string
  shape: string
}

// The order of X declarations covers the whole expression, including
// exponents. Only the chosen number or set of ranks is taken to a lesson.
export function practiceParts(move?: Declaration) {
  const action = move?.action
  const result: Piece[] = []
  if (action?.type !== 'play' || !action.cards?.length) return result
  let index = 0
  function add(cards: string[], label: string, value?: string) {
    const text = sequence(cards)
    const start = index
    const number = digits(text.replaceAll('X', () => String(action?.jokers?.[index++] ?? 'X')))
    if (!/^[1-9][0-9]*$/.test(number) || (value && value !== number)) return
    const values = action?.jokers?.slice(start, index) ?? []
    const token = practiceToken(text.includes('X') ? number : text)
    const arrange = arrangeHand(text)
    const shape = text.includes('X') ? parseShape(text.replace('X', square)) : withHole(text)
    if (!token && !arrange && !shape) return
    if (!result.some((r) => r.number === number && r.cards === text)) {
      result.push({ label, cards: text, number, token, values, arrange, shape })
    }
  }
  if (sequence(action.cards) !== 'X' || action.factors?.length)
    add(action.cards, action.factors?.length ? '左辺' : '出した数', move?.value)
  for (const [i, factor] of (action.factors ?? []).entries()) {
    add(factor.cards, '因数' + (i + 1))
    index += factorLevels(factor)
      .slice(1)
      .flat()
      .filter((c) => c === 'X').length
  }
  return result
}
