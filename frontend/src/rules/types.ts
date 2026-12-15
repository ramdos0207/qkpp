// Seat numbers start at 0. Cards carry suit (As, 2h, Td, Jc) except X.
export const presets = {
  standard: '素数大富豪',
  beginner: '素数大富豪（初心者向け）',
  extended: '素数大富豪（拡張）',
  semiprime: '半素数大富豪',
  classic: '普通の大富豪',
}
export type Preset = keyof typeof presets
export type Param = {
  key: string
  description: string
  kind: 'integer' | 'boolean' | 'choice' | 'multiple' | 'cards'
  default: number
  min?: number
  max?: number
  options?: string[]
}
export type Module = {
  name: string
  hash: string
  wasm: string
  params: Param[]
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
  openHands: boolean
  modules: Module[]
  params: Record<string, number>
}
export function preset(id: Preset = 'standard'): Settings {
  const classic = id === 'classic',
    beginner = id === 'beginner'
  return {
    preset: id,
    base: 10,
    handSize: 11,
    decks: 0,
    jokers: classic ? 1 : 2,
    deck: Array.from('A23456789TJQK', (c, i) => (beginner && i % 2 ? 2 : 4) + '*' + c).join(','),
    penalty: beginner ? 1 : -1,
    refill: 'fifo',
    allow: [id === 'semiprime' ? 'semiprime' : 'prime'],
    factors: !classic,
    cut57: !classic,
    revolution1729: !classic,
    lockPass: classic,
    firstWin: false,
    openHands: false,
    modules: [],
    params: {},
  }
}
export type Factor = { cards: string[]; exponent: string[] }
export type Action = {
  type: 'draw' | 'play' | 'pass' | 'timeout' | 'leave' | 'give' | 'discard'
  cards?: string[]
  jokers?: number[]
  factors?: Factor[]
}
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
  giveTo?: number | null
  canDiscard?: boolean
  noDraw?: boolean
  team?: boolean
  reverse?: boolean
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
  estimate?: string
  comment?: string
  view: View // position after index actions
  deck: string[] // from top
  candidates: Candidate[]
  winRates: number[] // 0 to 100 for each seat
  mistake: boolean // next actual move considered a blunder
}
export type Shared = {
  id: string
  name: string
  settings: Settings
  author: string
  source: string
  own: boolean
}

export function modified(cfg: Settings) {
  return Object.entries(preset(cfg.preset)).some(
    ([key, v]) => JSON.stringify(cfg[key as keyof Settings]) !== JSON.stringify(v),
  )
}

export function parameterList(cfg: Settings): Param[] {
  const map = new Map<string, Param>()
  for (const rule of cfg.modules) {
    for (const p of rule.params) if (!map.has(p.key)) map.set(p.key, p)
  }
  return Array.from(map.values())
}

export const numbers = [
  { key: 'handSize', label: '配札', min: 1, max: 54, unit: '枚' },
  { key: 'base', label: '進数', min: 2, max: 36, unit: '進数' },
  {
    key: 'penalty',
    label: '誤宣言で引く枚数',
    min: -1,
    max: 54,
    unit: '枚',
    note: '-1で出した枚数と同じ',
  },
  { key: 'decks', label: 'デッキ数', min: 0, max: 64, unit: '組', note: '0で人数に応じて自動調整' },
  {
    key: 'jokers',
    label: '1組のジョーカー',
    min: 0,
    max: 54,
    unit: '枚',
    note: 'リストにXがあればそちらを優先',
  },
] as const
export const switches = [
  ['factors', '合成数出し'],
  ['cut57', '57で場を流す'],
  ['revolution1729', '1729で革命'],
  ['lockPass', 'パスしたら場が流れるまで休み'],
  ['firstWin', '1人上がったら終局'],
  ['openHands', 'オープン戦（全員の手札を公開）'],
] as const

export function validateDraft(cfg: Settings): string {
  for (const p of numbers) {
    const v = cfg[p.key]
    if (!Number.isInteger(v) || v < p.min || v > p.max)
      return p.label + 'は' + p.min + '〜' + p.max + 'の整数を指定してください。'
  }
  if (!cfg.allow.length) return '出せる数を1つ以上選んでください。'
  if (!cfg.deck.split(',').every((entry) => /^(?:[1-9][0-9]*\*)?[A2-9TJQKX]$/.test(entry.trim())))
    return '札のリストを確認してください。例　4*A,2,3,X'
  return ''
}
