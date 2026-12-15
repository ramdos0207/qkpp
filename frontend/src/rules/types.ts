// Seat numbers start at 0. Cards carry suit (As, 2h, Td, Jc) except X.
export const presets = {
  standard: '素数大富豪',
  beginner: '素数大富豪（初心者向け）',
  extended: '素数大富豪（拡張）',
  semiprime: '半素数大富豪',
  classic: '普通の大富豪',
}
export type Preset = keyof typeof presets
export const systemRules = {
  dealAll: {
    name: '全札配り',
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
  firstWin: {
    name: '1人上がったら終局',
    description: '最初の人が上がると終局します。残りの人は手札が少ない順に並びます。',
    group: '進行',
  },
  give: {
    name: '1枚渡す',
    description: '手札が2枚以上なら次の人に1枚渡せます。捨てる操作と合わせて手番に1回です。',
    group: '追加操作',
  },
  discard: {
    name: '1枚捨てる',
    description: '手札が2枚以上なら1枚捨てられます。渡す操作と合わせて手番に1回です。',
    group: '追加操作',
  },
  exchangeOrder: {
    name: '数字順で交換',
    description: '「前局の順位で札を交換」で、弱い順にA、2、3、…、K、Xとして札を選びます。',
    group: '配札',
  },
  sameCount: {
    name: '同じ枚数で返す',
    description: '場と同じ枚数の札を出します。式の右辺は数えません。',
    group: '出し方',
  },
  jokerCut: {
    name: '1枚のXで場流し',
    description: 'Xを1枚だけ出すと直ちに場が流れます。',
    group: '出し方',
  },
  numberOrder: {
    name: '大きい数で返す',
    description: '場より大きい数を出します。革命中は小さい数で返します。',
    group: '数の判定',
  },
  numberKind: {
    name: '出せる数の種類',
    description: '素数・半素数・合成数のうち、指定した種類以外の数は誤宣言です。',
    group: '数の判定',
  },
  factors: {
    name: '合成数出し',
    description: '合成数と素因数分解の式を同時に出せます。誤った式は誤宣言です。',
    group: '数の判定',
  },
  cut57: {
    name: '57で場流し',
    description: '式を付けずに57を出すと場が流れます。',
    group: '数の判定',
  },
  revolution1729: {
    name: '1729で革命',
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
    name: 'スペードの3でXを返す',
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
export type SystemRule = keyof typeof systemRules
export const maxModules = 24
export const numberRules: SystemRule[] = [
  'numberOrder',
  'numberKind',
  'factors',
  'cut57',
  'revolution1729',
]
export const classicRules: SystemRule[] = [
  'classicGroups',
  'stairs',
  'classicOrder',
  'spade3',
  'cut8',
  'classicRevolution',
]

export function activeRules(cfg: Settings): SystemRule[] {
  if (cfg.systemRules)
    return cfg.firstWin && !cfg.systemRules.includes('firstWin')
      ? [...cfg.systemRules, 'firstWin']
      : cfg.systemRules
  const classic = cfg.preset === 'classic'
  const rules: SystemRule[] = classic
    ? ['dealAll', 'diamondStart', 'exchange', 'sameCount', ...classicRules]
    : ['draw', 'refill', 'sameCount', 'numberOrder', 'numberKind', 'jokerCut', 'penalty']
  if (cfg.lockPass) rules.push('passLock')
  if (cfg.firstWin) rules.push('firstWin')
  if (!classic) {
    if (cfg.factors) rules.push('factors')
    if (cfg.cut57) rules.push('cut57')
    if (cfg.revolution1729) rules.push('revolution1729')
  }
  return rules
}
export function hasRule(cfg: Settings, id: SystemRule) {
  return activeRules(cfg).includes(id)
}
export function isClassic(cfg: Settings) {
  return hasRule(cfg, 'classicGroups')
}
export function isRaw(cfg: Settings) {
  return !isClassic(cfg) && !numberRules.some((id) => hasRule(cfg, id))
}
export function presetLabel(cfg: Settings) {
  return cfg.systemRules ? '組み合わせルール' : presets[cfg.preset]
}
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
  replaces?: SystemRule
}
export interface Settings {
  preset: Preset
  systemRules?: SystemRule[]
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
  estimate?: string
  comment?: string
  view: View // position after index actions
  deck: string[] // from top
  candidates: Candidate[]
  winRates: number[] // 0 to 100 for each seat
  mistake: boolean // next actual move considered a blunder
}
export type Edition = {
  id: string
  version: number
  at: number
  summary: string
}

export type Shared = Edition & {
  latest: string
  versions: number
  history?: Edition[]
  name: string
  settings: Settings
  author: string
  source: string
  own: boolean
}

export function modified(cfg: Settings) {
  if (cfg.systemRules) return true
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
  // A replacement always has a slot. Preserve all other part selections.
  const ids = [...activeRules(cfg)]
  let changed = false
  for (const m of modules) {
    if (m.replaces && !ids.includes(m.replaces)) {
      ids.push(m.replaces)
      changed = true
    }
  }
  return {
    ...cfg,
    ...(changed ? { systemRules: ids } : {}),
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

/** A standalone replacement needs a matching slot and a compatible table. */
export function standaloneSettings(m: Module): Settings {
  const id = m.replaces
  const classic =
    id &&
    (classicRules.includes(id) ||
      ['dealAll', 'exchange', 'exchangeOrder', 'diamondStart', 'passLock'].includes(id))
  const cfg = preset(classic ? 'classic' : 'standard')
  if (id) cfg.systemRules = activeRules(cfg)
  return withModules(cfg, [m])
}

export function moduleKey(m: Module) {
  return JSON.stringify([
    m.hash,
    m.replaces,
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
  const ids = activeRules(cfg)
  if (ids.some((id) => !Object.hasOwn(systemRules, id)) || new Set(ids).size !== ids.length)
    return '基本ルールの種類と重複を確認してください。'
  const replaced = new Set<SystemRule>()
  for (const m of cfg.modules) {
    if (!m.replaces) continue
    if (!ids.includes(m.replaces) || replaced.has(m.replaces))
      return '「' + m.name + '」の差し替え先が未指定か、他のルールと重複しています。'
    replaced.add(m.replaces)
  }
  if (cfg.modules.length > maxModules || parameterList(cfg).length > 64)
    return '名前付きルールは24個、設定項目は64個までです。'
  if (cfg.modules.reduce((size, m) => size + m.wasm.length, 0) > 128 * 1024)
    return '追加するWasmの合計は96KiB以内にしてください。'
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
