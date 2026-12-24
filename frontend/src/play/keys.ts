import { toast } from '../app'
import { ranks } from './draft'

/** Rank keys are independent of deck order, suit and the rule preset. */
export function rankKey(key: string) {
  if (!/^[0-9atjqkx]$/.test(key)) return
  return key === '1' ? 'A' : key === '0' ? 'T' : key.toUpperCase()
}

// In a declaration, 0 is zero and only T means ten.
export function jokerValue(key: string) {
  if (/^[0-9]$/.test(key)) return Number(key)
  if (/^[atjqk]$/.test(key)) return ranks.indexOf(key.toUpperCase())
}

export function jokerTarget(ids: number[], declared: Record<number, number>) {
  for (let i = ids.length - 1; i >= 0; i--) {
    if (declared[ids[i]] == null) return ids[i]
  }
  return ids.at(-1)
}

export function isEditableTarget(event: KeyboardEvent) {
  const node = event.target as HTMLElement | null
  return !!node?.closest('input,select,textarea,[contenteditable="true"],summary')
}

export function isButtonActivation(
  event: KeyboardEvent,
  allowCardEnter: boolean,
) {
  const key = event.key.toLowerCase()
  if (key !== 'enter' && key !== ' ') return false
  const node = event.target as HTMLElement | null
  if (!node?.closest('button,a')) return false
  if (key === 'enter' && allowCardEnter && node.closest('.card-btn')) return false
  return true
}

// A declaration consumes one value. Other shortcuts continue to work normally.
export function handleJokerKey(
  event: KeyboardEvent,
  id: number,
  leading: boolean,
  change: (id: number, value: number) => void,
) {
  const key = event.key.toLowerCase()
  if (key === 'shift') return id
  if (event.ctrlKey || event.metaKey) return
  const value = jokerValue(key)
  if (value == null) {
    if (key === 'escape' || key === 'v') event.preventDefault()
    return
  }
  event.preventDefault()
  if (value === 0 && leading) {
    toast('数の先頭には0を使えません。別の値を指定してください。', true)
    return id
  }
  change(id, value)
}
