import type { Identity } from '../app'
export const sources: Record<string, string> = {
  play: '対局',
  seen: '相手が出した',
  learn: '学習',
  factor: '素因数',
  lookup: '調べた',
  miss: '誤宣言',
  offline: '対面',
  import: '自己申告',
}
export type Entry = {
  number: string
  prime: boolean
  last: number
  count: number
  hnp: boolean
  discovery: boolean
  kinds: string[]
  recipes: string[]
}
export type Book = { entries: Entry[]; total: number; missing: string[]; owner: Identity }
export const numeric = (a: string, b: string) => a.length - b.length || a.localeCompare(b)

export type Sheet = {
  id: string
  at: number
  rank: number
  team: boolean
  won: boolean
  players: Identity[]
  label: string
  preset: string
  official: boolean
  ranked: boolean
  public: boolean
  delta: number | null
  rating: number | null
  moves: number
  left: boolean
  hall: boolean
  stars: boolean
  votes: number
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
