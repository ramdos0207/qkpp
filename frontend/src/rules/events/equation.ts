import { ranks } from '../../play/draft'
import type { Field, Form } from './types'

export const exponentFields = ['exponent', 'exponent2', 'exponent3']

// The server expands each visible repeat row into individual inputs. Only
// replace the generic form when all its fields fit the standard expression.
export function equationFor(
  fields: Field[],
  input: Form,
  symbol: (id: number) => string,
  radix: number,
) {
  const [main, factors, ...parts] = fields
  if (input.id !== 'play' || main?.type !== 'cards' || main.name !== 'cards') return
  if (factors && (factors.type !== 'repeat' || factors.name !== 'factors')) return
  const count = factors?.rows ?? 0
  const width = factors?.fields?.length ?? 0
  if (parts.length !== count * width || (count && (width < 2 || width > 4))) return

  let hint = ''
  function entry(field: Field) {
    const ids = input.cards[field.name] ?? []
    const solo = field === main && ids.length === 1 && !count
    const value = ids
      .map((id) => {
        const card = symbol(id)
        if (/^\d+$/.test(card)) return Number(card).toString(radix).toUpperCase()
        const rank = card[0]
        if (rank === 'X' && solo && input.declarations[id] == null) return 'X'
        const n = rank === 'X' ? input.declarations[id] : ranks.indexOf(rank)
        return n == null ? '?' : n.toString(radix).toUpperCase()
      })
      .join('')
    if (!value && field.min) hint ||= field.label + 'を手札から選んでください。'
    if (value.startsWith('0'))
      hint ||= '数の先頭には0を使えません。札の順番かXの宣言を変更してください。'
    if (value.includes('?')) hint ||= 'Xの宣言欄で値を選んでください。'
    return { field, value, length: ids.length }
  }
  const left = entry(main)
  let text = left.value || '□'
  const terms = []
  for (let i = 0; i < count; i++) {
    const [b, ...fields] = parts.slice(i * width, (i + 1) * width)
    const prefix = 'factors.' + i + '.'
    if (b.type !== 'cards' || b.name !== prefix + 'base') return
    if (fields.some((f, j) => f.type !== 'cards' || f.name !== prefix + exponentFields[j])) return
    const base = entry(b)
    const levels = fields.map(entry)
    let end = levels.length
    while (end && !levels[end - 1].length) end--
    // Keep gaps editable, and show one empty slot above the last filled level.
    terms.push({ base, levels: levels.slice(0, end + 1) })
    text += (i ? '*' : '=') + (base.value || '□')
    for (const level of levels.slice(0, end)) {
      if (!level.length) hint ||= '指数は途中を空けずに選んでください。'
      text += '^' + (level.value || '□')
    }
  }
  return { left, factors, terms, text, hint }
}

export type Equation = NonNullable<ReturnType<typeof equationFor>>
