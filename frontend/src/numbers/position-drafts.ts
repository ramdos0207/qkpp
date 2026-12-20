import { cached, remember } from '../app'
import { preset, presets, type MoveRecord } from '../rules/types'
import { defaults, position, type Content, type Draft, type Recording } from './position'

// Re-open layouts from before bot settings and parameter lists were saved.
// This storage is never an interchange format. See position-share for imports.
export function normalizeDraft(data: Content, level: number): Content {
  // Older drafts could keep this option set while editing a multi-seat deal.
  const noCpuTurn = !!data.noCpuTurn && data.hands.length === 2 && data.turn === 0
  return {
    ...defaults(level),
    ...data,
    noCpuTurn,
    hands: noCpuTurn ? [data.hands[0], ''] : data.hands,
    own: noCpuTurn ? 0 : (data.own ?? 0),
    seat: noCpuTurn ? 1 : (data.seat ?? 1),
    settings: { ...preset(data.settings.preset), ...data.settings },
  }
}

export function id() {
  const bytes = crypto.getRandomValues(new Uint8Array(16))
  return Array.from(bytes, (n) => n.toString(16).padStart(2, '0')).join('')
}

export function drafts(key: string) {
  const list = cached<Draft[]>(key, [])
  if (!Array.isArray(list)) return []
  const level = cached('level', 2)
  return list
    .filter(
      (d) =>
        d?.id && Array.isArray(d.data?.hands) && Object.hasOwn(presets, d.data?.settings?.preset),
    )
    .map((d) => ({ ...d, data: normalizeDraft(d.data, level) }))
}

function write(key: string, entries: Draft[]) {
  if (entries.length > 50)
    throw new Error('下書きは50件までです。不要な下書きを削除してから保存してください。')
  if (!remember(key, entries))
    throw new Error('下書きを更新できません。画面を閉じずに端末の保存領域を確認してください。')
  return entries
}

// A line belongs to the exact initial position, independently of title,
// explanation, or bot level. Changing the deal creates a separate draft.
export function attached(draft: Draft | undefined, value: Content) {
  if (!draft?.recording) return
  try {
    const { log, cursor } = draft.recording
    if (
      !Array.isArray(log) ||
      !log.length ||
      log.length > 512 ||
      !log.every((m) => m?.action?.type)
    )
      return
    if (!Number.isInteger(cursor) || cursor < 0 || cursor > log.length) return
    if (JSON.stringify(position(draft.data)) === JSON.stringify(position(value)))
      return draft.recording
  } catch {
    // A half-edited layout can be saved even when not playable yet.
  }
}

export function saveDraft(
  key: string,
  data: Content,
  source?: Pick<Draft, 'id' | 'at'>,
  recording?: Recording,
) {
  const list = drafts(key)
  const latest = list.find((d) => d.id === source?.id)
  // Another tab changed (or removed) this draft. Preserve both edits.
  const stale = !!source && source.at !== latest?.at
  const keep = stale ? undefined : attached(latest, data)
  const forked = stale || (!!latest?.recording && !keep)
  const entry: Draft = {
    id: source && !forked ? source.id : id(),
    data: structuredClone(data),
    recording: structuredClone(recording ?? keep),
    at: Math.max(Date.now(), (latest?.at ?? 0) + 1),
  }
  return {
    entry,
    forked,
    stale,
    entries: write(key, [entry, ...list.filter((d) => d.id !== entry.id)]),
  }
}

export function removeDraft(key: string, target: Draft) {
  const latest = drafts(key)
  if (!latest.some((d) => d.id === target.id && d.at === target.at))
    throw new Error('別の画面で下書きが変わりました。最新の内容を確認してください。')
  return write(
    key,
    latest.filter((d) => d.id !== target.id),
  )
}

export type Reference = { log: MoveRecord[]; symbolsOnly: boolean }
export type Editing = { data: Content; source?: Pick<Draft, 'id' | 'at'>; reference?: Reference }
const sessions = new Map<string, Editing>()
export function preserve(owner: string, editing: Editing) {
  sessions.set(owner, structuredClone(editing))
  try {
    sessionStorage.setItem('qk.position.work.' + owner, JSON.stringify(editing))
    return true
  } catch {
    return false
  }
}

export function resume(owner: string, level: number): Editing | undefined {
  try {
    const state: Editing =
      sessions.get(owner) ||
      JSON.parse(sessionStorage.getItem('qk.position.work.' + owner) || 'null')
    if (
      !state ||
      !Array.isArray(state.data?.hands) ||
      state.data.hands.length < 2 ||
      !Object.hasOwn(presets, state.data.settings?.preset)
    )
      return
    return {
      data: normalizeDraft(structuredClone(state.data), level),
      source: state.source,
      reference: state.reference,
    }
  } catch {
    return
  }
}
