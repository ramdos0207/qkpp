import { derived } from 'svelte/store'
import { call } from '../app'
import { query, type Result } from '../query'
import type { Sheet } from './model'

export const moveLabels: Record<string, string> = {
  play: '札を出す',
  prime: '素数',
  factors: '合成数出し',
  cut57: '57で場を流す',
  revolution: '革命',
  joker: 'ジョーカー使用',
  afterDraw: '引いてから出す',
  long: '5枚以上の出し方',
  faces: 'T・J・Q・Kだけで2枚以上',
  out: '上がり',
  miss: '誤宣言',
  pass: 'パス',
  timeout: '時間切れ',
  clear: '場を流す',
  draw: 'ドロー',
  transfer: '渡す・捨てる',
}

const initialSearch = () => ({
  term: '',
  kind: '',
  by: '',
  cards: 0,
  minCards: 0,
  numericOnly: false,
})
export type MoveSearch = ReturnType<typeof initialSearch>

export const initialFilters = () => ({
  q: '',
  preset: '',
  rating: '' as '' | 'rated' | 'casual',
  players: 0,
  against: '',
  outcome: '',
  start: '',
  end: '',
  sort: '',
  custom: '',
})
export type Filters = ReturnType<typeof initialFilters>
const date = (day: number) => new Date(day * 86400000).toISOString().slice(0, 10)
export const batchSize = 100

export function historyFilter({ rating, ...f }: Filters) {
  const midnight = (date: string) => Date.parse(date + 'T00:00:00+09:00')
  return {
    ...f,
    ranked: rating === 'rated',
    casual: rating === 'casual',
    sort: f.sort === 'search' ? '' : f.sort,
    start: f.start ? midnight(f.start) : undefined,
    end: f.end ? midnight(f.end) + 86400000 : undefined,
  }
}

// A trend needs every ranked match in commit order, even if the list is
// sorted by turns. Stop loading when the profile is closed or replaced.
export function rankedHistory(handle: string, enabled: boolean) {
  const params = { handle, filter: { ranked: true } }
  return derived(
    query<Sheet[]>('stats.history', params, enabled),
    (first, set) => {
      if (first.data?.length !== batchSize) return set(first)
      let active = true
      set({})
      void remaining(first.data, params, () => active)
        .then((data) => {
          if (active) set({ data })
        })
        .catch((error) => {
          if (active) set({ error: error.message })
        })
      return () => {
        active = false
      }
    },
    {} as Result<Sheet[]>,
  )
}

export async function remaining(first: Sheet[], params: object, active: () => boolean) {
  const rows = first.slice()
  while (active() && rows.length && rows.length % batchSize === 0) {
    // Leave room for other requests under the connection's 60 messages/s limit.
    const started = performance.now()
    const next = await call<Sheet[]>('stats.history', { ...params, before: rows.at(-1)!.id })
    rows.push(...next)
    if (next.length < batchSize) break
    const pause = 30 - (performance.now() - started)
    if (pause > 0) await new Promise((resolve) => setTimeout(resolve, pause))
  }
  return rows
}

export function strategyFilter(path: string, day: number) {
  const p = new URLSearchParams(path)
  const f = initialFilters()
  const s = initialSearch()
  const kind = p.get('kind') || ''
  if (Object.hasOwn(moveLabels, kind)) s.kind = kind
  if (kind === 'revolution') s.term = '1729'
  s.by = 'self'
  s.cards = Number(p.get('cards')) || 0
  s.numericOnly = true
  f.preset = p.get('preset') || ''
  f.players = Number(p.get('people')) || 0
  const match = p.get('matchType')
  if (match === 'rated' || match === 'casual') f.rating = match
  if (match === 'bot' || match === 'human') f.against = match
  const days = Number(p.get('days'))
  if ([7, 30, 365].includes(days)) f.start = date(day + 1 - days)
  return { filters: f, search: s }
}
