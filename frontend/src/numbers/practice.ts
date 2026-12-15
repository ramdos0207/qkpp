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

const noteKey = (uid: string) => storage(uid) + '.notes'
export const noteLimit = 120
function notes(uid: string): Record<string, string> {
  const raw = cached<unknown>(noteKey(uid), {})
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {}
  return Object.fromEntries(
    Object.entries(raw).filter(
      ([key, text]) =>
        /^[1-9][0-9]{0,15}$/.test(key) && typeof text === 'string' && text.length <= noteLimit,
    ),
  )
}

export function practiceNote(uid: string, token: string) {
  return notes(uid)[digits(token)] ?? ''
}

// The note is attached to the number, even if a different spelling of it
// comes up for review (e.g. AK instead of J3). Never add to a stale list.
export function savePracticeNote(uid: string, token: string, text: string) {
  const number = digits(token)
  if (!readPractice(uid).some((v) => digits(v) === number))
    throw new Error('この数をもう一度暗記リストに追加してください。')
  if (text.length > noteLimit)
    throw new Error('メモを' + noteLimit + '文字以内で入力してください。')
  const next = notes(uid)
  if (text.trim()) next[number] = text.trim()
  else delete next[number]
  if (!remember(noteKey(uid), next))
    throw new Error('メモを保存できません。端末の保存領域を確認してください。')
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
  const list = readPractice(uid)
  if (!list.includes(token)) return list
  if (practiceNote(uid, token)) savePracticeNote(uid, token, '')
  return write(
    uid,
    list.filter((v) => v !== token),
  )
}
