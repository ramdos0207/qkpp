import type { Identity } from '../app'
export const sources: Record<string, string> = {
  play: '対局',
  seen: '相手が出した',
  learn: '学習',
  factor: '素因数',
  lookup: '調べた',
  miss: '誤宣言',
  custom: '自己申告',
}
export type Entry = {
  number: string
  prime: boolean
  first: number
  firstKind: string
  last: number
  count: number
  hnp: boolean
  discovery: boolean
  kinds: string[]
  recipes: string[]
}
export type BookPage = { entries: Entry[]; matched: number }
export type Book = BookPage & {
  total: number
  missing: string[]
  owner: Identity
  found: number
  discoveries: number
  sizes: number[]
  cards: number[]
  played: [string, string][]
}
export type SkyBook = {
  stars: [string, boolean, number, string, number, boolean, boolean][]
}
export const percent = (n: number, d: number) => (d ? ((100 * n) / d).toFixed(1) + '%' : '—')
export const numeric = (a: string, b: string) => a.length - b.length || a.localeCompare(b)

export const ratingGroups: Record<string, string> = { 2: '2人戦', 3: '3人以上' }

export type Sheet = {
  search: null | {
    total: number
    hits: { step: number; player: number; number: string; text: string; penalty: boolean }[]
  }
  bot: boolean
  id: string
  at: number
  rank: number | null
  team: boolean
  won: boolean
  players: (Identity & {
    rank: number
    left: boolean
    rating: number | null
    delta: number | null
  })[]
  label: string
  preset: string
  official: boolean
  ranked: boolean
  public: boolean
  delta: number | null
  rating: number | null
  moves: number
  turns: number
  fields: { cards: number; turns: number }[]
  moreFields: boolean
  left: boolean
}

// Center at 1, moving to the right and then counterclockwise.
// Each ring's maximum (2k+1)^2 lies in the lower right corner.
export function position(n: number): [number, number] {
  const k = Math.ceil((Math.sqrt(n) - 1) / 2)
  const d = (2 * k + 1) ** 2 - n
  if (d <= 2 * k) return [k - d, k]
  if (d <= 4 * k) return [-k, 3 * k - d]
  if (d <= 6 * k) return [d - 5 * k, -k]
  return [k, d - 7 * k]
}
export function ulam(side: number) {
  const limit = side * side
  const offset = (side - 1) / 2
  const composite = new Uint8Array(limit + 1)
  const points: { x: number; y: number; n: string }[] = []
  for (let n = 2; n <= limit; n++) {
    if (composite[n]) continue
    for (let i = n * n; i <= limit; i += n) composite[i] = 1
    const [x, y] = position(n)
    points.push({ x: x + offset, y: y + offset, n: n.toString() })
  }
  return points
}

// Find the ring without converting a long decimal to an imprecise Number.
// Ring k spans (2k-1)^2 + 1 through (2k+1)^2.
function root(n: bigint) {
  if (n < 2n) return n
  let x = 1n << BigInt(Math.ceil(n.toString(2).length / 2))
  while (true) {
    const next = (x + n / x) >> 1n
    if (next >= x) return x
    x = next
  }
}
export function exactPosition(decimal: string): [bigint, bigint] {
  const n = BigInt(decimal)
  const k = (root(n - 1n) + 1n) / 2n
  const d = (2n * k + 1n) ** 2n - n
  if (d <= 2n * k) return [k - d, k]
  if (d <= 4n * k) return [-k, 3n * k - d]
  if (d <= 6n * k) return [d - 5n * k, -k]
  return [k, d - 7n * k]
}
