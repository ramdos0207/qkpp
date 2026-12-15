import { ids, install, toggle } from './composition'
import {
  activeRules,
  hasRule,
  moduleKey,
  systemRules,
  validateDraft,
  withModules,
  type Module,
  type Settings,
  type SystemRule,
} from './types'

export type Piece = { key: string; name: string; group: string; id?: SystemRule; m?: Module }
export function ingredients(from: Settings): Piece[] {
  const used = new Set(activeRules(from))
  const pieces: Piece[] = ids.flatMap((id) => {
    if (!used.has(id)) return []
    const replacement = from.modules.find((m) => m.replaces === id)
    const { name, group } = systemRules[id]
    return [
      {
        key: id,
        name: replacement ? replacement.name + '（' + name + 'の差し替え）' : name,
        group,
        id,
        m: replacement,
      },
    ]
  })
  for (const [i, m] of from.modules.entries())
    if (!m.replaces) pieces.push({ key: 'plus-' + i, name: m.name, group: '追加の処理', m })
  return pieces
}

export const details = [
  ['pack', '札のリスト・ジョーカー・デッキ数'],
  ['size', '最初の手札枚数'],
  ['base', '進数'],
  ['open', '手札の公開設定'],
  ['values', '対応する設定値'],
] as const

/** Copy just the named pieces, not the other preset's defaults. In particular
 * visibility changes require explicitly copying the public hand setting. */
export function merge(before: Settings, from: Settings, selection: string[]) {
  const parts = ingredients(from).filter((p) => selection.includes(p.key))
  const custom = from.modules.filter((m) => parts.some((p) => p.m === m))
  const selected = parts.flatMap((p) => (p.id ? [p.id] : []))
  let next = structuredClone(before)
  for (const id of selected) next = toggle(next, id, true)
  // Explicitly choosing an original implementation restores it even when a
  // local override occupies that slot. Unrelated replacements survive.
  const keep = next.modules.filter(
    (m) =>
      !m.replaces ||
      !selected.includes(m.replaces) ||
      custom.some((c) => moduleKey(c) === moduleKey(m)),
  )
  if (keep.length !== next.modules.length) next = withModules(next, keep)
  for (const m of custom) {
    if (!next.modules.some((item) => moduleKey(item) === moduleKey(m)))
      next = install(next, structuredClone(m))
  }
  if (selection.includes('pack'))
    Object.assign(next, { deck: from.deck, decks: from.decks, jokers: from.jokers })
  if (selection.includes('size')) next.handSize = from.handSize
  if (selection.includes('base')) next.base = from.base
  if (selection.includes('open')) next.openHands = from.openHands
  const shared = new Set<string>()
  if (selection.includes('values')) {
    if (selected.includes('numberKind')) next.allow = [...from.allow]
    if (selected.includes('penalty')) next.penalty = from.penalty
    if (selected.includes('refill')) next.refill = from.refill
    for (const p of custom.flatMap((m) => m.params)) {
      if (
        next.modules.some(
          (r) =>
            !custom.some((c) => moduleKey(c) === moduleKey(r)) &&
            r.params.some((t) => t.key === p.key),
        )
      )
        shared.add(p.description)
      if (p.kind !== 'list') next.params[p.key] = from.params[p.key] ?? p.default
      else if (p.key !== 'deck') next.lists[p.key] = from.lists?.[p.key] ?? p.list ?? ''
    }
  }
  const removed = activeRules(before).filter((id) => !hasRule(next, id))
  const dropped = before.modules.filter(
    (m) => !next.modules.some((c) => moduleKey(c) === moduleKey(m)),
  )
  const missing = parts.some(
    (p) =>
      (p.id && !hasRule(next, p.id)) ||
      (p.m && !next.modules.some((m) => moduleKey(m) === moduleKey(p.m!))),
  )
  const error = missing
    ? '同時に使えないルールがあります。選択を見直してください。'
    : validateDraft(next)
  return { next, parts, removed, dropped, shared: [...shared], error, custom }
}
