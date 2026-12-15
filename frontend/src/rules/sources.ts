import builtins from './builtins.json'
import { examples } from './compiler'
import type { Maker } from './drafts'
import { moduleKey, type Module, type Shared, type Settings } from './types'

// Keep a preset's editable source next to its local draft only. The code text
// is neither necessary for a server decision nor part of a room's settings.
export type Sources = Record<string, Maker>
export function findSource(m: Module, local: Sources, shared: Shared[]): Maker | undefined {
  const key = moduleKey(m)
  if (local[key]) return local[key]
  const example = (builtins as Module[]).findIndex((b) => moduleKey(b) === key)
  if (example >= 0 && examples[example]) {
    const item = examples[example]
    return {
      source: item.source,
      params: m.params,
      sample: item.test,
      field: example === 4 ? '47' : '',
    }
  }
  const reference = shared.find(
    (r) => r.source && r.settings.modules.length === 1 && moduleKey(r.settings.modules[0]) === key,
  )
  if (reference)
    return {
      source: reference.source,
      params: m.params,
      sample: 'QK',
      field: '',
      replaces: m.replaces,
    }
}
export function sourcesFor(settings: Settings, local: Sources, shared: Shared[]) {
  const out: Sources = {}
  for (const m of settings.modules) {
    const item = findSource(m, local, shared)
    if (item) out[moduleKey(m)] = item
  }
  return out
}
