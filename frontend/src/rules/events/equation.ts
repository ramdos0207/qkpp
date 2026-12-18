import { ranks } from '../../play/draft'
import type { Field, Form } from './types'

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
  if (parts.length !== count * 2) return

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
    const [b, e] = parts.slice(i * 2, i * 2 + 2)
    if (
      b.type !== 'cards' ||
      b.name !== 'factors.' + i + '.base' ||
      e.type !== 'cards' ||
      e.name !== 'factors.' + i + '.exponent'
    )
      return
    const base = entry(b)
    const exponent = entry(e)
    terms.push({ base, exponent })
    text += (i ? '*' : '=') + (base.value || '□') + (exponent.value ? '^' + exponent.value : '')
  }
  return { left, factors, terms, text, hint }
}

export type Equation = NonNullable<ReturnType<typeof equationFor>>
