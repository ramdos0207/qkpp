import { call, go } from '../app'
import type { PuzzlePosition } from './position'
import type { Action, Field, MoveRecord, Preset } from '../rules/types'
import { notation, sequence } from './notation'

export type Puzzle = {
  id: string
  title: string
  author: string
  handle: string | null
  official: boolean
  mine: boolean
  collection: string
  preset: Preset
  noCpuTurn: boolean
  rating: number
  attempts: number
  solves: number
  attempted: boolean
  solved: boolean
}
export type Catalog = {
  today: string | null
  rating: number
  items: Puzzle[]
  solved: number
}
export type Proof = { winner: number | null; best: Action; winning: Action[]; line: Action[] }
export type Attempt = {
  puzzle: Puzzle
  hands: string[][]
  deck: string[]
  discard: string[]
  field: Field | null
  drew: boolean
  revolution: boolean
  log: MoveRecord[]
  nonce: string
  finished: boolean
  won: boolean
  gaveUp: boolean
  delta: number
  hint?: string
  intended?: string
  solution?: Proof
  position?: PuzzlePosition
}
export type Run = {
  id: string
  hand: string[]
  step: number
  log: string[]
  penalty: number
  elapsed: number
  remaining: number
  mistake: boolean
  record: boolean
}
export type Score = { name: string; handle: string; time: number; steps: number; at: number }

export const raceRules =
  '素数・合成数出し・57・1729を使って、手札を出し切るまでの時間を競います。毎回、場は空です。'
export const racePenalties = '1枚引くと3秒、誤宣言すると10秒加算されます。'
export const raceModes = [
  {
    path: 'time',
    name: 'タイムアタック',
    deal: '毎回ランダムな11枚で挑戦します。',
    ranking: '最速記録',
  },
  {
    path: 'daily',
    name: 'デイリーチャレンジ',
    deal: '全員共通の11枚です。毎日0時（日本時間）に入れ替わります。',
    ranking: '今日の順位',
  },
] as const
export type RaceMode = (typeof raceModes)[number]

// Only an explicit start should replace the player's run, never a visit to the rankings.
type RacePath = RaceMode['path']
let pendingRace: RacePath | undefined
export function startRace(path: RacePath) {
  pendingRace = path
  go('/learn/' + path)
}

export function takeRaceStart(path: RacePath) {
  const start = pendingRace === path
  pendingRace = undefined
  return start
}

export async function solver(op: 'learn.move' | 'learn.verify', payload: object) {
  const { ticket } = await call<{ ticket: string }>(op, payload)
  for (let i = 0; i < 100; i++) {
    await new Promise<void>((resolve) => setTimeout(resolve, i < 5 ? 100 : 300))
    const row = await call<{ ready: boolean; proof?: Proof }>('learn.poll', {
      ticket,
    })
    if (row.ready) return { ticket, proof: row.proof }
  }
  throw new Error('計算に時間がかかっています。少し待ってからもう一度お試しください。')
}
export function puzzleNotation(action: Action, classic: boolean) {
  // In ordinary Daifugo even a single 8 can leave a different staircase
  // depending on its suit. Keep these distinct in solutions.
  if (classic && action.type === 'play' && action.cards?.some((c) => c.length > 1)) {
    const suits: Record<string, string> = { s: '♠', h: '♥', d: '♦', c: '♣' }
    return action.cards.map((c) => (suits[c[1]] || '') + c[0]).join('・')
  }
  return notation(action)
}
export function moveName(entry: MoveRecord, classic: boolean) {
  return entry.action.type === 'draw'
    ? sequence(entry.drawn) + 'を引く'
    : puzzleNotation(entry.action, classic)
}
export function elapsed(ms: number) {
  const value = Math.max(0, Math.floor(ms / 10))
  return (
    Math.floor(value / 6000) +
    ':' +
    String(Math.floor(value / 100) % 60).padStart(2, '0') +
    '.' +
    String(value % 100).padStart(2, '0')
  )
}
