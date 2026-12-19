// Seat numbers start at 0. Cards carry suit (As, 2h, Td, Jc) except X.
export const presets = {
  standard: '素数大富豪',
  beginner: '素数大富豪（初心者向け）',
  composite: '合成数大富豪',
  semiprime: '半素数大富豪',
  classic: '普通の大富豪',
}
export type Preset = keyof typeof presets
export const openHandsLabel = '手札公開（オープン戦）'
export const featureDescriptions = {
  dealAll: {
    name: 'すべての札を配る',
    description: '配札枚数の指定を使わず、全員に山札を配り切ります。',
    group: '配札',
  },
  diamondStart: {
    name: 'ダイヤの3から開始',
    description: 'ダイヤの3を持つ人が最初の手番です。誰も持っていなければ卓の設定に従います。',
    group: '配札',
  },
  exchange: {
    name: '前局の順位で札を交換',
    description:
      '1位と最下位は2枚、2位と下から2位は1枚を交換します。通常は大富豪の強さで選びます。',
    group: '配札',
  },
  draw: {
    name: '手番に1枚ドロー',
    description: '出す前に、山札から1枚だけ引けます。',
    group: '進行',
  },
  refill: {
    name: '捨て札で山札を補充',
    description: '山札の補充に指定した方法で、捨て札を再利用します。',
    group: '進行',
  },
  passLock: {
    name: 'パスしたら休み',
    description: 'パスした人は場が流れるまで休みます。',
    group: '進行',
  },
  penalty: {
    name: '誤宣言で札を引く',
    description: '誤宣言で指定枚数を引きます。外すと手番だけを消費します。',
    group: '進行',
  },
  sameCount: {
    name: '同じ枚数で返す',
    description: '場と同じ枚数の札を出します。式の右辺は数えません。',
    group: '出し方',
  },
  jokerCut: {
    name: 'Xの1枚出し',
    description: 'Xを1枚だけ出すと直ちに場が流れます。同じ人が3回連続で出すと失格です。',
    group: '出し方',
  },
  numberOrder: {
    name: '大きい数で返す',
    description: '場より大きい数を出します。革命中は小さい数で返します。',
    group: '数の判定',
  },
  numberKind: {
    name: '出せる数の種類',
    description: '特殊役を除き、式なしで出せるのは指定した種類の数だけです。',
    group: '数の判定',
  },
  factors: {
    name: '合成数出し',
    description: '合成数と素因数分解の式を同時に出せます。誤った式は誤宣言です。',
    group: '数の判定',
  },
  cut57: {
    name: 'グロタンカット',
    description: '式を付けずに57を出すと場が流れます。',
    group: '数の判定',
  },
  revolution1729: {
    name: 'ラマヌジャン革命',
    description: '式を付けずに1729を出すと数の強さが逆転します。',
    group: '数の判定',
  },
  classicGroups: {
    name: '同じ数字の組',
    description: '普通の大富豪の組で判定します。Xは代わりの札として使い、数の判定は行いません。',
    group: '普通の大富豪',
  },
  stairs: {
    name: '階段',
    description: '同じスートの連続した3枚以上も組にできます。3から2までの順です。',
    group: '普通の大富豪',
  },
  classicOrder: {
    name: '強い組で返す',
    description: '場より強い組で返します。3が最弱で、2、Xの順に強くなります。',
    group: '普通の大富豪',
  },
  spade3: {
    name: 'スペ3返し',
    description: 'Xの1枚出しにスペードの3で返すと場が流れます。',
    group: '普通の大富豪',
  },
  cut8: {
    name: '8切り',
    description: '8を含む組を出すと場が流れます。階段の8を補うXも含みます。',
    group: '普通の大富豪',
  },
  classicRevolution: {
    name: '同数4枚・階段5枚で革命',
    description: '同じ数字4枚以上、または階段5枚以上で強さが逆転します。',
    group: '普通の大富豪',
  },
}
export type PresetFeature = keyof typeof featureDescriptions
export const classicRules: PresetFeature[] = [
  'classicGroups',
  'stairs',
  'classicOrder',
  'spade3',
  'cut8',
  'classicRevolution',
]

export function presetFeatures(cfg: Settings): PresetFeature[] {
  const classic = cfg.preset === 'classic'
  const rules: PresetFeature[] = classic
    ? ['dealAll', 'diamondStart', 'exchange', 'sameCount', ...classicRules]
    : ['draw', 'refill', 'sameCount', 'numberOrder', 'numberKind', 'jokerCut', 'penalty']
  if (classic) rules.push('passLock')
  if (!classic) {
    if (cfg.factors) rules.push('factors')
    if (cfg.cut57) rules.push('cut57')
    if (cfg.revolution1729) rules.push('revolution1729')
  }
  return rules
}
export function hasRule(cfg: Settings, id: PresetFeature) {
  return presetFeatures(cfg).includes(id)
}
export function isClassic(cfg: Settings) {
  return hasRule(cfg, 'classicGroups')
}
export function presetLabel(cfg: Settings) {
  return presets[cfg.preset]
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
  openHands: boolean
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
    allow: id === 'composite' ? [] : [id === 'semiprime' ? 'semiprime' : 'prime'],
    factors: !classic,
    cut57: !classic,
    revolution1729: !classic,
    openHands: false,
  }
}
export type Factor = { cards: string[]; exponent: string[]; tower?: string[][] }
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
export interface DrawEffect {
  drawTo?: number // zero-based seat. No card identities are included.
  drawRequested?: number
  drawCount?: number // omitted when none were available
}
export interface MoveRecord extends DrawEffect {
  seat: number
  giveTo?: number
  leadTo?: number // changed leader after this trick, zero-based
  action: Action
  value: string // '' for non-plays
  penalty: boolean
  drawn: string[] // hidden cards replaced with '?'
  clear: boolean
  revolution: boolean // after action
  out: boolean
  disqualified?: boolean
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
  line?: Action[]
  action: Action
  value: string
  text: string
  reason: string
}
export interface Review {
  visibleSeats?: number[]
  visibleHands?: string[][]
  estimate?: string
  comment?: string
  view: View // position after index actions
  deck: string[] // from top
  candidates: Candidate[]
  winRates: number[] // 0 to 100 for each seat
  mistake: boolean // next actual move considered a blunder
}
export function modified(cfg: Settings) {
  return Object.entries(preset(cfg.preset)).some(
    ([key, v]) => JSON.stringify(cfg[key as keyof Settings]) !== JSON.stringify(v),
  )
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
  },
  { key: 'decks', label: 'デッキ数', min: 0, max: 16, unit: '組', note: '0で人数に応じて自動調整' },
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
] as const

export function validateDraft(cfg: Settings): string {
  for (const p of numbers) {
    const v = cfg[p.key]
    if (!Number.isInteger(v) || v < p.min || v > p.max)
      return p.label + 'は' + p.min + '〜' + p.max + 'の整数を指定してください。'
  }
  if (!cfg.allow.length && !(cfg.preset === 'composite' && cfg.factors))
    return '式なしで出せる数を1つ以上選んでください。'
  const cards = cardList(cfg.deck)
  if (!cards.length || (!cards.includes(14) && cards.length + cfg.jokers > 216))
    return '1組の枚数を216枚以内にし、札のリストを確認してください。例　4*A,2,3,X'
  if (
    Array.from({ length: 13 }, (_, i) => cards.filter((c) => c === i + 1).length).some(
      (n) => n > 64,
    ) ||
    cards.filter((c) => c === 14).length > 54
  )
    return '1組につき各数字は64枚、Xは54枚までです。'
  return ''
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
