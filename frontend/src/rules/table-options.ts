import type { Param } from './types'
import type { Program } from './conditions'

export type Opening = {
  byRank: boolean
  target: number
  first: boolean
  noJoker: boolean
  count: number
  targetKey: string
  countKey: string
}
export const limits = {
  hand: ['手番の人の手札', 'get(0,0)', 128, '枚'],
  field: ['場の枚数', 'get(3,0)', 128, '枚'],
  remaining: ['山札の残り', 'get(18,0)', 1024, '枚'],
  turn: ['手番の席', '(get(6,0)+1)', 16, '番'],
  moves: ['これまでの操作', 'get(21,0)', 512, '回'],
  rank: ['手番の人の前局の順位', 'get(30,get(6,0))', 16, '位'],
  revolution: ['革命中', 'get(5,0)', 1, ''],
  drew: ['ドロー済み', 'get(17,0)', 1, ''],
  fieldStair: ['場が階段', 'get(23,0)', 1, ''],
} as const
export const operators = { eq: 'と同じ', ne: 'と違う', gte: '以上', lte: '以下' }
const signs = { eq: '==', ne: '!=', gte: '>=', lte: '<=' }
export const forbidden = [
  [1, 'ドロー'],
  [32, '1枚渡す'],
  [64, '1枚捨てる'],
] as const
export type Limit = {
  subject: keyof typeof limits
  op: keyof typeof operators
  value: number
  mask: number
  key: string
}
export const visibility = {
  all: '制限なし',
  none: 'すべて伏せる',
  team: '味方以外を伏せる',
  actor: '手番の人を伏せる',
  seat: '指定席だけ伏せる',
}
export type Mask = {
  players: keyof typeof visibility
  audience: keyof typeof visibility
  seat: number
}
export function openingText(t: Opening) {
  return (
    (t.byRank ? '前局' + t.target + '位' : '席' + t.target) +
    '　' +
    [t.noJoker ? 'Xなし' : '', t.first ? '先手' : '', t.count ? t.count + '枚追加' : '']
      .filter(Boolean)
      .join('・')
  )
}
export function limitText(t: Limit) {
  const [name, , max, unit] = limits[t.subject]
  const when =
    max === 1 ? (t.value ? 'のとき' : 'でないとき') : t.value + unit + operators[t.op] + 'のとき'
  return (
    name +
    when +
    '　' +
    forbidden
      .filter(([v]) => t.mask & v)
      .map(([, name]) => name)
      .join('・') +
    'を禁止'
  )
}
export function maskText(t: Mask) {
  const caption = (id: keyof typeof visibility) =>
    id === 'seat' ? '席' + t.seat + 'を伏せる' : visibility[id]
  return '対局者は' + caption(t.players) + '、観戦者は' + caption(t.audience)
}
export function candidates(text: string) {
  return [
    ...new Set(
      text
        .normalize('NFKC')
        .toUpperCase()
        .replaceAll('1', 'A')
        .split(/[、,\s]+/)
        .filter(Boolean),
    ),
  ]
}
// Only emit integer literals, declared parameter positions and expressions
// from the tables above. The original names stay in the parameter schema.
export function tableCode(p: Program, params: Param[]) {
  function setting(key: string, value: number, min: number, max: number, label: string) {
    if (typeof key !== 'string' || !Number.isInteger(value) || value < min || value > max)
      throw new Error(label + 'は' + min + '〜' + max + 'の整数を指定してください。')
    if (!key) return String(value)
    const result = 'param(' + params.length + ')'
    params.push({ kind: 'integer', key, default: value, min, max, description: label })
    return result
  }
  const code: string[] = []
  const t = p.opening
  if (t) {
    const target = setting(t.targetKey, t.target, 1, 16, t.byRank ? '前局の順位' : '対象の席')
    const count = setting(t.countKey, t.count, 0, 54, '追加する枚数')
    const mask = p.setup | (t.noJoker ? 8 : 0) | (t.first ? 16 : 0)
    const seat = t.byRank ? 'get(29,' + target + '-1)-1' : target + '-1'
    code.push(
      [
        'export function setup(): i32 {',
        '  const seat=' + seat,
        ...(t.byRank ? ['  if (seat<0) return ' + p.setup] : []),
        '  return (seat<<16) | (' + count + '<<8) | ' + mask,
        '}',
      ].join('\n'),
    )
  } else if (p.setup) code.push('export function setup(): i32 { return ' + p.setup + ' }')
  if (p.limits) {
    if (!Array.isArray(p.limits) || p.limits.length > 4)
      throw new Error('操作の制限は4件までです。')
    const tests = p.limits.map((r) => {
      if (
        !Object.hasOwn(limits, r.subject) ||
        !Object.hasOwn(signs, r.op) ||
        !Number.isInteger(r.mask) ||
        !r.mask ||
        (r.mask & 97) !== r.mask
      )
        throw new Error('制限する条件と操作を選んでください。')
      const [label, read, max] = limits[r.subject]
      const low = r.subject === 'rank' || r.subject === 'turn' ? 1 : 0
      const value = setting(r.key, r.value, low, max, label)
      const guard = r.subject === 'rank' ? read + '>0 && ' : ''
      return (
        '  if (' + guard + read + (max === 1 ? '==' : signs[r.op]) + value + ') result |= ' + r.mask
      )
    })
    if (tests.length)
      code.push(
        [
          'export function forbid(): i32 {',
          '  let result=0',
          ...tests,
          '  return result',
          '}',
        ].join('\n'),
      )
  }
  const m = p.mask
  if (m) {
    const seat = setting('', m.seat, 1, 16, '伏せる席')
    const flags = { all: 0, none: 1, team: 2, actor: 4, seat: Number(seat) << 8 }
    if (!Object.hasOwn(flags, m.players) || !Object.hasOwn(flags, m.audience))
      throw new Error('手札を見せる範囲を選んでください。')
    code.push(
      'export function conceal(): i32 { return get(31,0)<0 ? ' +
        flags[m.audience] +
        ' : ' +
        flags[m.players] +
        ' }',
    )
  }
  if (p.suggestions) {
    if (typeof p.suggestions !== 'string' || p.suggestions.length > 128)
      throw new Error('候補は128文字以内で入力してください。')
    const rows = candidates(p.suggestions)
    if (rows.length > 8 || rows.some((s) => !/^[A2-9TJQK]{1,8}$/.test(s)))
      throw new Error('候補はA〜Kの札1〜8枚で、8通りまで入力してください。')
    if (rows.length)
      code.push(
        [
          'export function suggest(): i32 {',
          '  const i=get(27,0)',
          ...rows.map(
            (s, i) =>
              '  if (i==' +
              i +
              ') return <i32>0x' +
              Array.from(s, (c) => ' A23456789TJQK'.indexOf(c).toString(16)).join(''),
          ),
          '  return 0',
          '}',
        ].join('\n'),
      )
  }
  return code
}
