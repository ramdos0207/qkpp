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
