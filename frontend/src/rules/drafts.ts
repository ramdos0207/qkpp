import { cached, remember } from '../app'
import type { Param, Settings, SystemRule } from './types'
import type { Program } from './conditions'
import type { Context, Suite } from './samples'

export type Maker = {
  replaces?: SystemRule
  source: string
  params: Param[]
  sample: string
  field: string
}
export type Draft = {
  name: string
  at: number
  context?: Context
  project:
    | {
        kind: 'preset'
        seats?: number
        suite?: Suite
        settings: Settings
        sources?: Record<string, Maker>
      }
    | { kind: 'code'; editor: Maker }
    | { kind: 'builder'; program: Program; sample: string; field: string }
}

const key = (id: string) => 'rules.drafts.v1.' + id
export function drafts(id: string) {
  const saved = cached<Draft[]>(key(id), [])
  return Array.isArray(saved) ? saved : []
}

export function saveDraft(id: string, entry: Draft) {
  const updated = [entry, ...drafts(id).filter((r) => r.name !== entry.name)]
  if (updated.length > 30) throw new Error('下書きは30件までです。不要な下書きを削除してください。')
  if (!remember(key(id), updated))
    throw new Error('端末に保存できません。ブラウザの保存容量や設定を確認してください。')
}

export function removeDraft(id: string, entry: Draft) {
  const updated = drafts(id).filter((r) => r.name !== entry.name || r.at !== entry.at)
  if (!remember(key(id), updated))
    throw new Error('下書きを削除できません。もう一度お試しください。')
}

// Short-lived recovery stays in the editor tab. Named drafts are independent:
// changing a sample or reloading the page cannot overwrite a saved project.
export type Recovery = {
  slot: 'preset' | 'code' | 'builder' | 'policy'
  draft: Draft
  base?: Extract<Draft['project'], { kind: 'preset' }>
  editing?: string
  label?: string
}
const transient = (id: string) => 'qk.rules.recovery.v1.' + id

export function recall(id: string): Recovery[] {
  if (!id) return []
  try {
    const rows = JSON.parse(sessionStorage.getItem(transient(id)) ?? '[]') as Recovery[]
    return Array.isArray(rows) ? rows.filter((r) => r?.draft?.project && r.slot).slice(0, 4) : []
  } catch {
    return []
  }
}
function updateRecovery(id: string, entries: Recovery[]) {
  try {
    if (!id) return false
    if (entries.length) sessionStorage.setItem(transient(id), JSON.stringify(entries))
    else sessionStorage.removeItem(transient(id))
    return true
  } catch {
    return false
  }
}
export function recoverLater(id: string, entry: Recovery) {
  return updateRecovery(id, [entry, ...recall(id).filter((r) => r.slot !== entry.slot)])
}
export function forget(id: string, slot: Recovery['slot']) {
  return updateRecovery(
    id,
    recall(id).filter((r) => r.slot !== slot),
  )
}
