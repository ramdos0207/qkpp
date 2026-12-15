import { derived, get, readable, writable } from 'svelte/store'
import { cached, me, remember } from '../app'
import { install } from './composition'
import type { Maker } from './drafts'
import {
  activeRules,
  moduleKey,
  systemRules,
  validateDraft,
  type Module,
  type Settings,
} from './types'

export interface Entry {
  rule: Module
  maker?: Maker
  at: number
  note: string
}
const prefix = 'rules.library.v1.'
const revision = writable(0)
const changed = () => revision.update((n) => n + 1)
const web = readable(0, (set) => {
  function refresh(event: StorageEvent) {
    if (!event.key || event.key.startsWith('qk.' + prefix)) set(Date.now())
  }
  window.addEventListener('storage', refresh)
  return () => window.removeEventListener('storage', refresh)
})
function read(id: string): Entry[] {
  if (!id) return []
  const rows = cached<Entry[]>(prefix + id, [])
  if (!Array.isArray(rows)) return []
  return rows
    .filter((r) => r && typeof r.note === 'string')
    .filter(
      ({ rule: m }) =>
        m &&
        typeof m.name === 'string' &&
        typeof m.wasm === 'string' &&
        typeof m.hash === 'string' &&
        (!m.replaces || Object.hasOwn(systemRules, m.replaces)) &&
        Array.isArray(m.params) &&
        m.params.every((p) => p && typeof p.key === 'string'),
    )
    .slice(0, 64)
}

export const library = derived([me, revision, web], ([$me]) => read($me.id))

function edit(change: (old: Entry[]) => Entry[]) {
  const id = get(me).id
  if (!id) throw new Error('利用者の情報を読み込んでいます。少し待って保存してください。')
  const rows = change(read(id))
  if (rows.length > 64)
    throw new Error('手元のルールは64件までです。使わなくなったものを一覧から外してください。')
  if (!remember(prefix + id, rows))
    throw new Error('端末に保存できません。空き容量とブラウザーの設定を確認してください。')
  changed()
}

// An entry keeps the parameter declarations, never the current overrides,
// room information, invitation credentials, or the name of a private room.
export function pin(items: { rule: Module; maker?: Maker }[]) {
  edit((old) => {
    const prior = new Map(old.map((e) => [moduleKey(e.rule), e]))
    const added: Entry[] = []
    const seen = new Set<string>()
    for (const item of items) {
      if (!item.rule.name.trim()) throw new Error('ルールに名前を付けてください。')
      const k = moduleKey(item.rule)
      if (seen.has(k)) continue
      seen.add(k)
      const current = prior.get(k)
      if (current && (current.maker || !item.maker)) continue
      added.push({ ...item, at: Date.now(), note: current?.note || '' })
      prior.delete(k)
    }
    return [...added, ...prior.values()]
  })
}
export function changeEntry(original: Entry, note?: string) {
  edit((old) => {
    const i = old.findIndex((e) => moduleKey(e.rule) === moduleKey(original.rule))
    if (i < 0 || old[i].at !== original.at || old[i].note !== original.note)
      throw new Error('別のタブで変更されています。一覧を読み直してからもう一度お試しください。')
    if (note === undefined) old.splice(i, 1)
    else old[i].note = note.trim().slice(0, 160)
    return old
  })
}

export function searchRule(m: Module, text: string, ...extra: string[]) {
  const terms = text.trim().normalize('NFKC').toLowerCase().split(/\s+/)
  const description = m.replaces ? systemRules[m.replaces] : undefined
  const haystack = [
    m.name,
    m.hash,
    description?.name,
    description?.description,
    description?.group,
    ...m.params.flatMap((p) => [p.description, p.key]),
    ...extra,
  ]
    .join(' ')
    .normalize('NFKC')
    .toLowerCase()
  return terms.every((word) => haystack.includes(word))
}

export function assemble(before: Settings, chosen: Module[]) {
  const selected = new Set(before.modules.map(moduleKey))
  const slots = new Set()
  let config = before
  let error = ''
  for (const m of chosen) {
    if (selected.has(moduleKey(m))) continue
    if (m.replaces && slots.has(m.replaces)) {
      error = '「' + systemRules[m.replaces].name + '」の差し替えは1つだけ選んでください。'
      break
    }
    if (m.replaces) slots.add(m.replaces)
    selected.add(moduleKey(m))
    config = install(config, structuredClone(m))
  }
  const actual = new Set(config.modules.map(moduleKey))
  if (!error && chosen.some((m) => !actual.has(moduleKey(m))))
    error = '普通の大富豪の組と数を比べるルールは一緒に使えません。どちらかを外してください。'
  const removed = activeRules(before).filter((id) => !activeRules(config).includes(id))
  const lost = before.modules.filter((m) => !actual.has(moduleKey(m)))
  return { config, error: error || validateDraft(config), removed, lost }
}
