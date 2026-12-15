import { customLimit, parseShape, shapes } from './families'

export type Review = {
  day: number
  attempts: number
  streak: number
  note: string
}
export type Journal = Record<string, Review>
export const blank: Review = { day: 0, attempts: 0, streak: 0, note: '' }

export function readJournal(stored: unknown) {
  const journal: Journal = {}
  if (!stored || typeof stored !== 'object') return journal
  let personal = 0
  for (const [shape, r] of Object.entries(stored)) {
    if (!shape || parseShape(shape) !== shape || !r || typeof r !== 'object') continue
    if (![r.day, r.attempts, r.streak].every((v) => Number.isSafeInteger(v) && v >= 0)) continue
    if (r.streak > r.attempts || (!shapes.includes(shape) && ++personal > customLimit)) continue
    journal[shape] = {
      day: r.day,
      streak: r.streak,
      attempts: r.attempts,
      note: typeof r.note === 'string' ? r.note.slice(0, 120) : '',
    }
  }
  return journal
}

export function record(old: Review = blank, today: number, independent: boolean): Review {
  // Repeated practice today should not multiply the next interval.
  return {
    ...old,
    day: today,
    attempts: old.attempts + 1,
    streak: !independent ? 0 : old.day === today ? Math.max(1, old.streak) : old.streak + 1,
  }
}

export function due(r: Review) {
  return r.day + [1, 1, 3, 7, 14, 30][Math.min(5, r.streak)]
}

export function recommend(list: string[], journal: Journal, today: number, current = '') {
  function group(r: Review) {
    if (!r.attempts) return 2
    if (due(r) <= today) return r.streak ? 1 : 0
    return r.streak ? 4 : 3
  }
  return list
    .filter((s) => s !== current)
    .sort((a, b) => {
      const x = journal[a] ?? blank
      const y = journal[b] ?? blank
      return group(x) - group(y) || due(x) - due(y)
    })[0]
}

export function status(r: Review | undefined, today: number) {
  if (!r?.attempts) return ''
  if (!r.streak) return '復習'
  if (due(r) <= today) return '見直し'
  return '自力正解'
}
