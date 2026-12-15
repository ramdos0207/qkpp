import { get, writable } from 'svelte/store'
import { cached, me, remember, toast } from '../app'
import type { Sheet } from './board'

// Separate entries let two scorekeepers at a venue append from different
// tabs without writing over a shared array. A saved copy is immutable.
export type Copy = { id: string; at: number; data: Sheet }
export const copiesLimit = 40
export const shelfChanged = writable(0)
export const shelfPrefix = 'sheets.'
export const ownerOf = (user: { id: string; guest: boolean }) =>
  user.guest || !user.id ? 'guest' : 'member.' + user.id
const prefix = (owner: string) => shelfPrefix + owner + '.'
const refresh = () => shelfChanged.update((n) => n + 1)

export function savedSheets(owner: string) {
  const rows: Copy[] = []
  try {
    const first = 'qk.' + prefix(owner)
    for (const key of Object.keys(localStorage)) {
      if (!key.startsWith(first)) continue
      const row = cached<Copy | null>(key.slice(3), null)
      if (
        row &&
        key === first + row.id &&
        /^[a-f0-9]{32}$/.test(row.id) &&
        Number.isFinite(row.at) &&
        typeof row.data?.title === 'string' &&
        typeof row.data?.text === 'string' &&
        typeof row.data?.members === 'object' &&
        row.data.members &&
        !Array.isArray(row.data.members) &&
        typeof row.data?.offline === 'boolean'
      )
        rows.push(row)
    }
  } catch {
    // Browsers may block persistent storage. Saving still shows an error.
  }
  return rows.sort((a, b) => b.at - a.at)
}

export function caption(sheet: Sheet) {
  return (
    sheet.title.trim() ||
    Array.from(
      new Set(
        sheet.text
          .split('\n')
          .map((s) => s.split(/[:：]/)[0].trim())
          .filter(Boolean),
      ),
    )
      .slice(0, 3)
      .join('・')
      .slice(0, 60) ||
    '無題の数譜'
  )
}
export function sameSheet(a: Sheet, b: Sheet) {
  const ids = (value: Sheet) =>
    Object.keys(value.members)
      .sort()
      .filter((n) => value.members[n])
      .map((n) => [n, value.members[n]])
  return (
    a.text === b.text &&
    a.title === b.title &&
    a.offline === b.offline &&
    JSON.stringify(ids(a)) === JSON.stringify(ids(b))
  )
}

function save(owner: string, data: Sheet) {
  if (!data.text.trim()) throw new Error('数譜が空です。先に対局を記録してください。')
  const rows = savedSheets(owner)
  if (rows.some((row) => sameSheet(row.data, data))) return false
  if (rows.length >= copiesLimit)
    throw new Error(
      '控えは' + copiesLimit + '件までです。「取り込む」で不要な控えを削除してください。',
    )
  const bytes = crypto.getRandomValues(new Uint8Array(16))
  const id = Array.from(bytes, (n) => n.toString(16).padStart(2, '0')).join('')
  if (!remember(prefix(owner) + id, { id, at: Date.now(), data }))
    throw new Error('この端末に控えを保存できません。数譜をファイルに保存してください。')
  refresh()
  return true
}
export function keepCopy(data: Sheet) {
  try {
    const owner = ownerOf(get(me))
    const done = save(owner, data)
    toast(
      done
        ? 'この端末に控えを保存しました。「取り込む」で開けます。'
        : '同じ内容の控えを保存済みです。',
    )
    return true
  } catch (e) {
    toast((e as Error).message, true)
    return false
  }
}

// Protect the active draft when opening a file, another local copy, or a
// fresh recording from the clock. Do not silently clear it on quota error.
export function replaceable(current: Sheet, incoming: Sheet) {
  if (!current.text.trim() || sameSheet(current, incoming)) return true
  try {
    if (save(ownerOf(get(me)), current)) toast('入力中だった数譜をこの端末の控えに残しました。')
    return true
  } catch (e) {
    toast((e as Error).message, true)
    return false
  }
}
export function discardCopy(owner: string, row: Copy) {
  if (owner !== 'guest' && owner !== ownerOf(get(me))) return
  if (
    !confirm(
      '「' +
        caption(row.data) +
        '」の控えをこの端末から削除しますか？保存した対局記録には影響しません。',
    )
  )
    return
  try {
    localStorage.removeItem('qk.' + prefix(owner) + row.id)
    refresh()
  } catch {
    toast('控えを削除できません。端末の保存設定を確認してください。', true)
  }
}
