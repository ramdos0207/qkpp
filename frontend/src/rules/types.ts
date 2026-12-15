// Seat numbers start at 0. Cards carry suit (As, 2h, Td, Jc) except X.
export const presets = {
  standard: '素数大富豪',
  beginner: '素数大富豪（初心者向け）',
  extended: '素数大富豪（拡張）',
  semiprime: '半素数大富豪',
  classic: '普通の大富豪'
}
export type Preset = keyof typeof presets
export type Param = {
  key: string; description: string; kind: 'integer' | 'boolean' | 'choice' | 'multiple' | 'cards'
  default: number; min?: number; max?: number; options?: string[]
}
export type Module = {
  name: string; hash: string; wasm: string; params: Param[]
}
export interface Settings {
  preset: Preset
  base: number
  handSize: number
  decks: number // 0 = automatic
  jokers: number // per deck
  deck: string // cards excluding jokers
  penalty: number // -1 = pay by count
  refill: 'fifo' | 'shuffle' | 'none'
  allow: ('prime' | 'semiprime' | 'composite')[]
  factors: boolean
  cut57: boolean
  revolution1729: boolean
  lockPass: boolean
  firstWin: boolean
  modules: Module[]
  params: Record<string,number>
}
export function preset(id: Preset = 'standard'): Settings {
  const classic = id === 'classic', beginner = id === 'beginner'
  return {
    preset: id, base: 10, handSize: 11, decks: 0, jokers: classic ? 1 : 2,
    deck: Array.from('A23456789TJQK', (c,i) => (beginner && i%2 ? 2 : 4)+'*'+c).join(','),
    penalty: beginner ? 1 : -1, refill: 'fifo',
    allow: [id === 'semiprime' ? 'semiprime' : 'prime'],
    factors: !classic, cut57: !classic, revolution1729: !classic,
    lockPass: classic, firstWin: false, modules: [], params: {}
  }
}
export type Factor = { cards: string[], exponent: string[] }
export type Action = { type:'draw'|'play'|'pass'|'timeout'|'leave', cards?: string[], jokers?: number[], factors?: Factor[] }
export interface Field {
  seat: number
  cards: string[]
  jokers: number[]
  value: string // always decimal, X for lone joker
  stair: boolean
}
export interface MoveRecord {
  seat: number
  action: Action
  value: string // '' for non-plays
  penalty: boolean
  drawn: string[] // hidden cards replaced with '?'
  clear: boolean
  revolution: boolean // after action
  out: boolean
  text: string // score sheet fragment, no name
}
export interface View {
  turn: number
  rank: number[] // ordered seats
  left: number[] // resigned seats
  passed: number[] // passed seats
  hands: string[][] // hidden cards replaced with '?'
  field: Field | null
  revolution: boolean
  drew: boolean
  remaining: number // available cards in draw pile including refill
  finished: boolean
  log: MoveRecord[]
}
export interface Candidate {
  action: Action
  value: string
  text: string
  reason: string
}
export interface Review {
  view: View // position after index actions
  deck: string[] // from top
  candidates: Candidate[]
  winRates: number[] // 0 to 100 for each seat
  mistake: boolean // next actual move considered a blunder
}
