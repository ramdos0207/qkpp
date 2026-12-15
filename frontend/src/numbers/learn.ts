import { call } from '../app'
import type { Position } from '../play/api'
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
  rating: number
  attempts: number
  solves: number
  average: number | null
  votes: number
  vote: number | null
  attempted: boolean
  solved: boolean
}
export type Recent = {
  record: string
  id: string
  at: number
  won: boolean
  gaveUp: boolean
  marked: number
}
export type Catalog = {
  today: string | null
  rating: number
  items: Puzzle[]
  solved: number
  recent: Recent[]
}
export type Proof = { winner: number | null; best: Action; winning: Action[]; line: Action[] }
export type Study = { index: number; marked: boolean; ms: number }
export type Analysis = {
  position: Position
  discard: string[]
  drew: boolean
  proof: Proof
  line: MoveRecord[]
  played?: Action
  after: 0 | 1 | null
  response: MoveRecord[]
}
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
  study: Study[]
  intended?: string
  solution?: Proof
  position?: Position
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

export async function solver(op: 'learn.move' | 'learn.verify' | 'learn.analyze', payload: object) {
  const { ticket } = await call<{ ticket: string }>(op, payload)
  for (let i = 0; i < 100; i++) {
    await new Promise<void>((resolve) => setTimeout(resolve, i < 5 ? 100 : 300))
    const row = await call<{ ready: boolean; proof?: Proof; analysis?: Analysis }>('learn.poll', {
      ticket,
    })
    if (row.ready) return { ticket, proof: row.proof, analysis: row.analysis }
  }
  throw new Error('計算に時間がかかっています。少し待ってからもう一度お試しください。')
}
export function puzzleNotation(action: Action, classic: boolean) {
  // In ordinary Daifugo even a single 8 can leave a different staircase
  // depending on its suit. Keep these distinct in solutions and reviews.
  if (classic && action.type === 'play' && action.cards?.some((c) => c.length > 1)) {
    const suits: Record<string, string> = { s: '♠', h: '♥', d: '♦', c: '♣' }
    return action.cards.map((c) => (suits[c[1]] || '') + c[0]).join('・')
  }
  return notation(action)
}
export function moveName(entry: MoveRecord | undefined, classic: boolean) {
  if (!entry) return '解答を表示'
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
