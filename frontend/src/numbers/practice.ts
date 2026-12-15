import { cached, remember } from '../app'
import type { MoveRecord } from '../rules/types'
import { normalize, digits, sequence } from './notation'

export const practiceLimit = 200
const storage = (uid: string) => 'practice.' + (uid || 'guest')

// Use the actual order of the cards where possible. A declared zero may
// make a decimal value impossible to lay out without the original joker.
export function practiceToken(input: string): string {
  const token = normalize(input)
  const value = digits(token)
  if (value === '1' || !/^[1-9][0-9]{0,15}$/.test(value)) return ''
  return token.includes('0') ? value : token.replaceAll('1', 'A')
}

export function practiceMove(move?: MoveRecord) {
  if (!move?.value || move.action.type !== 'play') return ''
  const token = sequence(move.action.cards || [])
  return practiceToken(digits(token) === move.value ? token : move.value)
}

export function readPractice(uid: string) {
  const raw = cached<unknown>(storage(uid), [])
  if (!Array.isArray(raw)) return []
  return raw
    .filter((v): v is string => typeof v === 'string' && practiceToken(v) === v)
    .slice(0, practiceLimit)
}

function write(uid: string, list: string[]) {
  remember(storage(uid), list)
  if (JSON.stringify(readPractice(uid)) !== JSON.stringify(list)) {
    throw new Error('リストを保存できません。端末の保存領域を確認してください。')
  }
  return list
}

export function addPractice(uid: string, input: string) {
  const token = practiceToken(input)
  if (!token)
    throw new Error(
      '2以上で16桁以内の整数か札を入力してください。Xは宣言した値に置き換えてください。',
    )
  const list = readPractice(uid)
  if (list.some((v) => digits(v) === digits(token)))
    throw new Error('その数は登録済みです。別の数を入力してください。')
  if (list.length >= practiceLimit)
    throw new Error('リストの上限に達しました。登録済みの数を削除してください。')
  return write(uid, [token, ...list])
}

export function removePractice(uid: string, token: string) {
  return write(
    uid,
    readPractice(uid).filter((v) => v !== token),
  )
}
