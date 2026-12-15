import { get } from 'svelte/store'
import { cached, go, me, remember } from '../app'
import type { Sheet } from '../stats/model'
import type { Note } from '../play/notes'

export type Target = { id: string; index: number; key?: string }
export type Grade = 'again' | 'soon' | 'good'
export const labels: Record<Grade, string> = {
  again: 'もう一度',
  soon: '迷った',
  good: '手が浮かんだ',
}
export type Entry = Target & {
  next: number
  at: number
  grade: Grade
  count: number
  streak: number
}
type SetList = { id: string; name: string; questions: Target[] }
let shared: SetList | undefined
export const keyOf = (t: Target) => t.id + '/' + t.index

export function unique(targets: Target[]) {
  const seen = new Set<string>()
  return targets.filter((t) => {
    if (!t || !/^[a-zA-Z0-9_-]+$/.test(t.id) || !Number.isSafeInteger(t.index) || t.index < 0)
      return false
    const key = keyOf(t)
    if (seen.has(key)) return false
    seen.add(key)
    return true
  })
}
// The selection never crosses a tab or login. Even for an invitation-only
// table the route only contains the fixed name of the study page.
export function practice(name: string, items: Target[]) {
  const questions = unique(items)
    .slice(0, 500)
    .map(({ id, index, key }) => ({ id, index, key }))
  if (!questions.length) return
  shared = { id: get(me).id, name, questions }
  go('/learn/revisit')
}
export function incoming() {
  const item = shared
  shared = undefined
  return item?.id === get(me).id ? item : undefined
}
export function matches(games: Sheet[]) {
  return unique(
    games.flatMap(
      (game) => game.search?.hits.map((h) => ({ id: game.id, index: h.step - 1 })) ?? [],
    ),
  )
}
export function marked(notes: Note[]) {
  return unique(
    notes.filter((n) => n.game && n.index < n.game.total).map(({ id, index }) => ({ id, index })),
  )
}

const store = (id: string) => 'revisit.' + id
export function schedule(id: string) {
  const items = cached<Entry[]>(store(id), [])
  if (!Array.isArray(items)) return []
  return items
    .filter(
      (r) =>
        r &&
        typeof r.id === 'string' &&
        /^[a-zA-Z0-9_-]+$/.test(r.id) &&
        Number.isInteger(r.index) &&
        r.index >= 0 &&
        Number.isInteger(r.next) &&
        Number.isInteger(r.at) &&
        Object.hasOwn(labels, r.grade) &&
        !r.key,
    )
    .slice(0, 200)
}
export function due(items: Entry[], day: number) {
  return items.filter((r) => r.next <= day).sort((a, b) => a.next - b.next || a.at - b.at)
}
export function days(grade: Grade, streak: number) {
  return grade === 'again' ? 0 : grade === 'soon' ? 1 : ([3, 7, 14, 30][streak] ?? 30)
}
export function record(id: string, t: Target, day: number, grade: Grade) {
  if (!id || t.key || get(me).id !== id) return true
  const all = schedule(id)
  const old = all.find((e) => keyOf(e) === keyOf(t))
  // Multiple attempts on one day should never advance through the whole schedule.
  const last =
    old?.at === day && old.grade === 'good' ? Math.max(0, old.streak - 1) : (old?.streak ?? 0)
  const row: Entry = {
    id: t.id,
    index: t.index,
    next: day + days(grade, last),
    grade,
    at: day,
    count: (old?.count ?? 0) + 1,
    streak: grade === 'good' ? last + 1 : 0,
  }
  return remember(store(id), [row, ...all.filter((e) => keyOf(e) !== keyOf(t))].slice(0, 200))
}
export function remove(id: string, t?: Target) {
  if (!id || get(me).id !== id) return false
  return remember(store(id), t ? schedule(id).filter((e) => keyOf(e) !== keyOf(t)) : [])
}
export function pick(items: Target[], count: number, random: boolean) {
  const order = unique(items)
  if (random)
    for (let i = order.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1))
      ;[order[i], order[j]] = [order[j], order[i]]
    }
  return order.slice(0, count)
}
