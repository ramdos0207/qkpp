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
  kind: 'integer' | 'boolean' | 'choice' | 'multiple' | 'cards' | 'list'
  list?: string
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
  lists: Record<string, string>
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
    lists: {},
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
  singleJokers?: number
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
  visibleSeats?: number[]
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

/** Keep overrides for shared keys in use, and drop the rest on removal. */
export function withModules(cfg: Settings, modules: Module[]): Settings {
  const parameters = parameterList({ ...cfg, modules })
  return {
    ...cfg,
    modules,
    params: Object.fromEntries(
      parameters
        .filter((p) => p.kind !== 'list')
        .map((p) => [p.key, Object.hasOwn(cfg.params, p.key) ? cfg.params[p.key] : p.default]),
    ),
    lists: Object.fromEntries(
      parameters
        .filter((p) => p.kind === 'list' && p.key !== 'deck')
        .map((p) => [
          p.key,
          Object.hasOwn(cfg.lists ?? {}, p.key) ? cfg.lists[p.key] : (p.list ?? ''),
        ]),
    ),
  }
}

export function moduleKey(m: Module) {
  return JSON.stringify([
    m.hash,
    m.params.map((p) => [p.key, p.kind, p.min, p.max, p.default, p.options ?? [], p.list]),
  ])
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
  const cards = cardList(cfg.deck)
  if (!cards.length || (!cards.includes(14) && cards.length + cfg.jokers > 216))
    return '1組の枚数を216枚以内にし、札のリストを確認してください。例　4*A,2,3,X'
  const entries = cfg.modules.flatMap((m) => m.params)
  return validateParams(entries, cfg)
}

export function cardList(input: string) {
  const list: number[] = []
  if (!input || new TextEncoder().encode(input).length > 2048) return []
  for (const entry of input.split(',')) {
    const result = /^(?:([1-9][0-9]*)\*)?([A2-9TJQKX])$/.exec(entry.trim())
    if (!result) return []
    const count = Number(result[1] ?? 1)
    if (list.length + count > 216) return []
    const rank = 'A23456789TJQKX'.indexOf(result[2]) + 1
    for (let i = 0; i < count; i++) list.push(rank)
  }
  return list
}

export function validateParams(entries: Param[], cfg?: Settings) {
  for (const p of entries) {
    if (
      !/^[a-zA-Z0-9_]{1,48}$/.test(p.key) ||
      ['constructor', 'prototype', '__proto__'].includes(p.key)
    )
      return '共有キーは英数字と下線を使い、48文字以内にしてください。'
    const same = entries.find((e) => e.key === p.key)!
    if (
      same.kind !== p.kind ||
      JSON.stringify(same.options ?? []) !== JSON.stringify(p.options ?? [])
    )
      return '共有キー「' + p.key + '」の型と選択肢を揃えてください。'
    if (p.kind === 'list') {
      const list =
        cfg && p.key === 'deck'
          ? cfg.deck
          : cfg && Object.hasOwn(cfg.lists ?? {}, p.key)
            ? cfg.lists[p.key]
            : same.list
      if (!cardList(p.list ?? '').length || !cardList(list ?? '').length)
        return '「' + p.description + '」に216枚以内の札を指定してください。例　4*A,2,3,X'
    } else if (p.kind === 'integer') {
      const value = cfg && Object.hasOwn(cfg.params, p.key) ? cfg.params[p.key] : same.default
      if (
        ![p.default, value, p.min ?? 0, p.max ?? 0].every(
          (n) => Number.isInteger(n) && n >= -2147483648 && n <= 2147483647,
        ) ||
        [value, p.default].some((n) => n < (p.min ?? -2147483648) || n > (p.max ?? 2147483647))
      )
        return '「' + p.description + '」の範囲と値を確認してください。'
    } else if (p.kind === 'choice' || p.kind === 'multiple') {
      if (!p.options?.length || p.options.length > 16 || p.options.some((label) => !label.trim()))
        return '「' + p.description + '」には選択肢を1〜16個指定してください。'
    }
  }
  return ''
}
