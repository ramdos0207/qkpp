import { validateParams, type Param, type SystemRule } from './types'

import { effectCode, type Extra } from './draw-for'
import { unitsCheck } from './units'
import { tableCode, type Mask, type Opening, type Limit } from './table-options'
import { leadCode, type Lead } from './lead'

export const conditionTargets: SystemRule[] = [
  'sameCount',
  'jokerCut',
  'numberOrder',
  'numberKind',
  'factors',
  'cut57',
  'revolution1729',
  'classicOrder',
  'spade3',
  'cut8',
  'classicRevolution',
]

export const ranks = 'A23456789TJQKX'

type Measure = 'integer' | 'cards' | 'suit' | 'switch' | 'list'
interface Subject {
  group: string
  label: string
  helper?: string
  kind: Measure
  expr: string
  initial?: number
  min?: number
  max?: number
}

const group = (
  group: string,
  kind: Measure,
  label: string,
  expr: string,
  initial?: number,
  max?: number,
  min?: number,
) => ({ group, kind, label, expr, initial, min, max })
const count = (label: string, expr: string, initial = 3) =>
  group('枚数', 'integer', label, expr, initial, 128)
const flag = (groupName: string, label: string, expr: string) =>
  group(groupName, 'switch', label, expr)
const anyCard = (label: string, expr: string) => group('出す札', 'cards', label, expr, 64)

export const subjects = {
  sequence: group('出す札', 'list', '札の並び', ''),
  first: anyCard('先頭の札', 'has($, get(1, 0))'),
  last: anyCard('末尾の札', 'has($, get(1, get(0, 0) - 1))'),
  contains: anyCard('選んだ札を1枚以上含む', 'matching($) > 0'),
  only: anyCard('選んだ札だけを使う', 'matching($) == get(0, 0)'),
  suit: group('出す札', 'suit', '先頭のスート', 'get(2, 0) == $', 1),
  flush: flag('出す札', 'すべて同じスート', 'flush()'),
  singleX: flag('出す札', 'Xの1枚出し', 'get(12, 0) != 0'),
  sameRank: flag('出す札', 'すべて同じ数字', 'sameRank()'),
  red: flag('出す札', 'すべて赤いスート', 'colorOnly(1)'),
  black: flag('出す札', 'すべて黒いスート', 'colorOnly(0)'),
  equalEnds: flag('出す札', '先頭と末尾が同じ札', 'get(1, 0) == get(1, get(0, 0) - 1)'),
  played: count('出す枚数', 'get(0, 0)'),
  used: count('式を含む枚数', 'get(19, 0)'),
  hand: count('手番の人の手札', 'get(16, get(6, 0))', 5),
  after: count('出したあとに残る手札', 'get(16, get(6, 0)) - get(19, 0)', 1),
  field: count('場の枚数', 'get(3, 0)', 0),
  pile: group('枚数', 'integer', '引ける枚数', 'get(18, 0)', 5, 99999),
  faces: count('T・J・Q・Kの枚数', 'matching(7680)', 2),
  wild: count('宣言したXの枚数', 'get(10, 0)', 1),
  fieldMore: flag('枚数', '場より多い枚数', 'get(3,0) > 0 && get(0,0) > get(3,0)'),
  fieldFewer: flag('枚数', '場より少ない枚数', 'get(3,0) > 0 && get(0,0) < get(3,0)'),
  right: count('因数と指数に使う札', 'get(19,0) - get(0,0)', 3),
  factorsCount: count('因数の個数', 'get(40,0)', 2),
  otherMin: count('ほかの参加者の最少手札', 'fewest()', 1),
  even: flag('枚数', '出す枚数が偶数', 'get(0, 0) % 2 == 0'),
  number: group('数と式', 'integer', '出す数（10進換算）', 'get(8, 0)', 1213, 2147483647, 1),
  prime: flag('数と式', '素数', '(get(9, 0) & 1) != 0'),
  composite: flag('数と式', '合成数', '(get(9, 0) & 4) != 0'),
  twin: flag(
    '数と式',
    '双子素数の片方',
    '(get(9, 0) & 1) != 0 && (primeOffset(-2) == 1 || primeOffset(2) == 1)',
  ),
  formula: flag('数と式', '因数式を付けた', 'get(11, 0) != 0'),
  valid: flag('数と式', '因数式が正しい', 'get(14, 0) != 0'),
  unitsMismatch: flag('数と式', '左右の一の位が違う（10進数）', 'unitsMismatch()'),
  larger: flag(
    '数と式',
    '場より数が大きい',
    'get(3,0) > 0 && !get(12,0) && !get(13,0) && get(4,0)>0',
  ),
  smaller: flag(
    '数と式',
    '場より数が小さい',
    'get(3,0) > 0 && !get(12,0) && !get(13,0) && get(4,0)<0',
  ),
  fieldValue: group('数と式', 'integer', '場の数（10進換算）', 'get(22,0)', 57, 2147483647, 1),
  free: flag('場と進行', '場が空いている', 'get(3, 0) == 0'),
  sameCount: flag('場と進行', '場と同じ枚数', 'get(3, 0) == get(0, 0)'),
  sameFirst: flag('場と進行', '場の先頭と同じ数字', 'get(3, 0) > 0 && get(32, 0) == get(1, 0)'),
  sameSuit: flag('場と進行', '場の先頭と同じスート', 'get(2, 0) != 0 && get(33, 0) == get(2, 0)'),
  onX: flag('場と進行', '場がX', 'get(13, 0) != 0'),
  revolution: flag('場と進行', '革命中', 'get(5, 0) != 0'),
  drawn: flag('場と進行', 'ドロー済み', 'get(17, 0) != 0'),
  opening: flag('場と進行', '対局の最初の操作', 'get(21, 0) == 0'),
  players: group('場と進行', 'integer', '対局人数', 'get(7, 0)', 4, 99999, 2),
  reverse: flag('場と進行', '進行が逆回り', 'get(36,0)!=0'),
  team: flag('場と進行', 'チーム戦', 'get(37,0)!=0'),
  prevMiss: flag('場と進行', '直前の操作が誤宣言', 'get(39,0)==8'),
  prevPass: flag('場と進行', '直前の操作がパス', 'get(39,0)==3'),
  prevTimeout: flag('場と進行', '直前の操作が時間切れ', 'get(39,0)==4'),
  seat: group('場と進行', 'integer', '手番の席番号', 'get(6,0)+1', 1, 99999, 1),
  actionCount: group('場と進行', 'integer', 'ここまでの操作数', 'get(21,0)', 1, 99999),
  passes: group('場と進行', 'integer', 'パス中の人数', 'passing()', 1, 99999),
  consecutiveX: group('場と進行', 'integer', 'X単独の連続回数', 'get(24,0)', 2, 99999),
  priorHas: group('出し札の履歴', 'cards', '過去の手に選んだ札がある', 'priorHas(@,$)', 64),
  priorFirst: group('出し札の履歴', 'cards', '過去の手の先頭', 'has($,get(51,@<<16))', 64),
  priorSuits: group('出し札の履歴', 'suit', '過去の手の先頭のスート', 'get(52,@<<16)==$', 1),
  priorSize: group('出し札の履歴', 'integer', '過去の手の枚数', 'get(48,@)', 2, 128, 1),
  priorSeat: group('出し札の履歴', 'integer', '過去に出した席番号', 'get(49,@)', 2, 99999, 1),
  priorClear: group('出し札の履歴', 'integer', 'その手からの場流しの回数', 'get(50,@)', 0, 8),
  priorRevolution: flag('出し札の履歴', 'その手を出した直後が革命中', 'get(53,@)!=0'),
  priorMe: flag('出し札の履歴', 'その手を出したのが自分', 'get(49,@)==get(6,0)+1'),
  priorRepeat: flag('出し札の履歴', 'その手と共通の数字を使う', 'priorRepeat(@)'),
  priorSuitMatch: flag(
    '出し札の履歴',
    'その手と先頭のスートが同じ',
    'get(52,@<<16)!=0 && get(52,@<<16)==get(2,0)',
  ),
  priorSuitRun: flag(
    '出し札の履歴',
    '同じ場で先頭のスートが2手続いた',
    'get(48,1)>0 && get(50,1)==0 && get(52,0)!=0 && get(52,0)==get(52,65536)',
  ),
  fieldStair: flag('普通の大富豪', '場が階段', 'get(23,0)!=0'),
  isStair: flag('普通の大富豪', '出した札が階段と判定済み', '(get(25,0)&1048576)!=0'),
  groupStronger: flag(
    '普通の大富豪',
    '場より強い組（革命前の順）',
    'get(3,0)>0 && ((get(25,0)>>16)&15)>get(22,0)',
  ),
  groupWeaker: flag(
    '普通の大富豪',
    '場より弱い組（革命前の順）',
    'get(3,0)>0 && ((get(25,0)>>16)&15)<get(22,0)',
  ),
  refused: flag('直前の判定', '拒否されている', '(get(25,0)&255)>=128'),
  flip: flag('直前の判定', '革命が付いている', '(get(25,0)&512)!=0'),
  accepted: flag('直前の判定', '受理されている', '(get(25, 0) & 255) == 1'),
  penalty: flag('直前の判定', '誤宣言になっている', '(get(25, 0) & 255) == 2'),
  cut: flag('直前の判定', '場流しが付いている', '(get(25, 0) & 256) != 0'),
} satisfies Record<string, Subject>

export type Topic = keyof typeof subjects
export const topics = Object.keys(subjects) as Topic[]
export const groups = [...new Set(topics.map((k) => subjects[k].group))]
export type Term = {
  past?: number
  topic: Topic
  op: 'eq' | 'gte' | 'lte' | 'ne'
  value: number
  cards: string
  key: string
}
export type Decision = { verdict: number; effects: number }
export type Branch = { any: boolean; terms: Term[]; then: Decision }
export type Program = {
  extra?: Extra
  onlyTable?: boolean
  lead?: Lead
  limits?: Limit[]
  mask?: Mask
  opening?: Opening
  suggestions?: string
  replaces?: SystemRule
  branches: Branch[]
  otherwise: Decision
  setup: number
  penalty: number
}

export const verdicts = [
  [0, '判定を引き継ぐ'],
  [1, '受理する'],
  [2, '誤宣言にする'],
  [128, '出せなくする'],
] as const
export const effects = [
  [256, '場を流す'],
  [512, '革命を起こす'],
  [1024, '逆回りにする'],
  [2048, '1人飛ばす'],
  [4096, '続けて出す'],
  [8192, 'ここで終局'],
  [16384, '前の効果を取り消す'],
] as const
export const startOptions = [
  [1, 'ドローなし'],
  [2, '逆回りで開始'],
  [4, '2対2のチーム戦'],
  [32, '1枚渡せる'],
  [64, '1枚捨てられる'],
] as const

export function term(topic: Topic = 'played'): Term {
  return { topic, op: 'eq', value: subjects[topic].initial ?? 0, cards: 'QK', key: '' }
}
export function branch(topic: Topic = 'sequence', effect = 256, verdict = 0): Branch {
  return { any: false, terms: [term(topic)], then: { verdict, effects: effect } }
}
function example(
  name: string,
  sample: string,
  first: Branch,
  otherwise = 0,
  setup = 0,
  field = '',
) {
  const program: Program = {
    branches: [first],
    otherwise: { verdict: otherwise, effects: 0 },
    setup,
    penalty: -1,
  }
  return { name, sample, field, program }
}
export const patterns = [
  example('QKで場を流す', 'QK', branch()),
  example('7で終わる素数で革命', '47', {
    ...branch('last', 512),
    terms: [term('last'), term('prime')],
  }),
  example('3枚までの速攻戦', 'KJQJ', {
    ...branch('played', 0, 128),
    terms: [{ ...term(), op: 'gte', value: 4 }],
  }),
  example('全出しでは合成数も許可', '6', {
    ...branch('after', 0, 1),
    terms: [{ ...term('after'), value: 0 }, term('composite'), term('penalty')],
  }),
  example('Xの1枚出しは禁止', 'X', branch('singleX', 0, 128)),
  example(
    '場の先頭と同じスートで返す',
    '2h3s',
    {
      ...branch('sameSuit', 0, 128),
      terms: [
        { ...term('free'), op: 'ne' },
        { ...term('sameSuit'), op: 'ne' },
      ],
    },
    0,
    0,
    'A3',
  ),
  example('正しい式で終局', '6=2*3', branch('valid', 8192)),
  example('偶数枚で逆回りとスキップ', 'QK', branch('even', 1024 | 2048)),
  example('絵札だけで続けて出す', 'KJQJ', {
    ...branch('only', 4096),
    terms: [{ ...term('only'), value: 7680 }],
  }),
  example('式の一の位が違えば出せない', 'T=2*3', branch('unitsMismatch', 0, 128)),
  example('残り1枚の人がいたら階段で続けて出す', '4h5h6h', {
    ...branch('isStair', 4096),
    terms: [term('isStair'), { ...term('otherMin'), value: 1 }],
  }),
  example('Xが2回続いたら次のXは禁止', 'X', {
    ...branch('singleX', 0, 128),
    terms: [term('singleX'), { ...term('consecutiveX'), op: 'gte' }],
  }),
  example('手札を残したら最初の手だけ場流し', 'QK', {
    ...branch('opening', 256),
    terms: [term('opening'), { ...term('after'), op: 'gte', value: 1 }],
  }),
  example('双子素数だけの2対2', '59', branch('twin', 0), 128, 4),
  example(
    '同じスートが2手続いたら縛り',
    '7c',
    {
      ...branch('priorSuitRun', 0, 128),
      terms: [term('priorSuitRun'), { ...term('priorSuitMatch'), op: 'ne' }],
    },
    0,
    0,
    '5h',
  ),
  example('前の場の最後と同じ数字は禁止', '57', {
    ...branch('priorRepeat', 0, 128),
    terms: [term('free'), { ...term('priorClear'), value: 1 }, term('priorRepeat')],
  }),
  example('Jのあと1手は絵札を禁止', 'QK', {
    ...branch('priorHas', 0, 128),
    terms: [
      { ...term('priorHas'), value: 1 << 10 },
      { ...term('contains'), value: 7168 },
    ],
  }),
  extraPattern('末尾が7なら隣の人が2枚引く', '47', {
    who: 'next',
    amount: 2,
    key: 'drawCount',
    any: false,
    terms: [term('last')],
  }),
  extraPattern('合成数出しで手札の少ない人が1枚引く', '6=2*3', {
    who: 'lowest',
    amount: 1,
    key: 'drawCount',
    any: false,
    terms: [term('valid'), term('formula')],
  }),
  extraPattern('手札を2枚にしたら前の人が引く', '23', {
    who: 'last',
    amount: 1,
    key: '',
    any: false,
    terms: [{ ...term('after'), value: 2 }],
  }),
  tablePattern('前局1位はXなしで2枚多く配る', {
    opening: {
      target: 1,
      byRank: true,
      first: false,
      noJoker: true,
      count: 2,
      targetKey: 'place',
      countKey: 'extraCards',
    },
  }),
  tablePattern('手札が11枚以上の人はドローなし', {
    limits: [{ subject: 'hand', op: 'gte', value: 11, key: 'handLimit', mask: 1 }],
  }),
  tablePattern('2対2で味方だけに手札を見せる', {
    setup: 4,
    mask: { players: 'team', audience: 'none', seat: 1 },
  }),
  tablePattern(
    '札を渡せるのは場が空のときだけ',
    {
      setup: 32,
      limits: [{ subject: 'field', op: 'gte', value: 1, key: '', mask: 32 }],
    },
    '23',
  ),
  tablePattern('絵札を使う候補を増やす', { suggestions: 'QK KQJ KJQJ JQK J3 AK' }),
  tablePattern('パスで流れたら次の人から', {
    lead: { when: 'passed', who: 'next', count: 3, seat: 1, rank: 7, key: '' },
  }),
  tablePattern('3枚以上の場が流れたら手札最多の人から', {
    lead: { when: 'count', who: 'most', count: 3, seat: 1, rank: 7, key: '' },
  }),
]

function tablePattern(name: string, options: Partial<Program>, field = '') {
  const value = example(name, 'QK', branch('accepted', 0), 0, 0, field)
  value.program = { ...value.program, ...options, onlyTable: true }
  return value
}

function extraPattern(name: string, sample: string, extra: Extra) {
  const first = example(name, sample, branch('accepted', 0))
  first.program.extra = extra
  return first
}
const functions = {
  priorHas: `function priorHas(k:i32, mask:i32):bool {
  for (let i=0; i<get(48,k); i++) {
    if ((mask & (1 << (get(51,(k<<16)|i)-1))) != 0) return true
  }
  return false
}`,
  priorRepeat: `function priorRepeat(k:i32):bool {
  let mask=0
  for (let i=0; i<get(48,k); i++) mask |= 1 << (get(51,(k<<16)|i)-1)
  for (let i=0; i<get(0,0); i++) if ((mask & (1 << (get(1,i)-1))) != 0) return true
  return false
}`,
  unitsMismatch: unitsCheck,
  sameRank: `function sameRank(): bool {
  for (let i=1; i<get(0,0); i++) if (get(1,i)!=get(1,0)) return false
  return true
}`,
  colorOnly: `function colorOnly(red:i32): bool {
  for (let i=0; i<get(0,0); i++) {
    let s=get(2,i)
    if (!s || ((s==2 || s==3) ? 1:0) != red) return false
  }
  return true
}`,
  fewest: `function fewest(): i32 {
  let n = 2147483647
  for (let i=0; i<get(7,0); i++) {
    if (i!=get(6,0) && (get(38,i)==0 || get(38,i)==-1)) n=min(n,get(16,i))
  }
  return n
}`,
  passing: `function passing(): i32 {
  let n = 0
  for (let i=0; i<get(7,0); i++) if (get(38,i)==-1) n++
  return n
}`,
  has: `function has(mask: i32, r: i32): bool {
  return (mask & (1 << (r - 1))) != 0
}`,
  matching: `function matching(mask: i32): i32 {
  let total = 0
  for (let i = 0; i < get(0, 0); i++) {
    if (has(mask, get(1, i))) total++
  }
  return total
}`,
  flush: `function flush(): bool {
  let first = get(2, 0)
  if (first == 0) return false
  for (let i = 1; i < get(0, 0); i++) {
    if (get(2, i) != first) return false
  }
  return true
}`,
  sequence: `function sequence(key: i32): bool {
  if (get(0, 0) != param(key)) return false
  for (let i = 0; i < get(0, 0); i++) {
    if (get(1, i) != card(key, i)) return false
  }
  return true
}`,
}
const operators = { eq: '==', ne: '!=', gte: '>=', lte: '<=' }
const marker = '// QK++ conditions v1 '

function decision(d: Decision) {
  if (
    !verdicts.some(([code]) => code === d.verdict) ||
    !Number.isInteger(d.effects) ||
    d.effects < 0 ||
    d.effects > 0x7f00 ||
    d.effects % 256
  )
    throw new Error('判定と効果を選び直してください。')
  return d.verdict === 2 || d.verdict === 128 ? d.verdict : d.verdict | d.effects
}

function generate(program: Program) {
  if (program.onlyTable && program.replaces)
    throw new Error('判定を差し替える場合は、出し札の条件を有効にしてください。')
  if (program.replaces !== undefined && !conditionTargets.includes(program.replaces))
    throw new Error('条件で差し替えられるルールを選んでください。')
  if (program.replaces && program.penalty !== -1)
    throw new Error(
      '判定を差し替えるときは誤宣言の枚数を-1に戻してください。枚数は別のルールで変更できます。',
    )
  if (
    program.branches.length < 1 ||
    program.branches.length > 5 ||
    !Number.isInteger(program.setup) ||
    program.setup < 0 ||
    (program.setup & 103) !== program.setup ||
    !Number.isInteger(program.penalty) ||
    program.penalty < -1 ||
    program.penalty > 54
  )
    throw new Error('開始時の設定・誤宣言の枚数を確認してください。')
  const params: Param[] = []
  const used = new Set<keyof typeof functions>()
  let twin = 0
  function condition(t: Term) {
    if (
      !Object.hasOwn(subjects, t.topic) ||
      !Object.hasOwn(operators, t.op) ||
      typeof t.cards !== 'string' ||
      typeof t.key !== 'string' ||
      !Number.isInteger(t.value)
    )
      throw new Error('条件と値を確認してください。')
    const spec: Subject = subjects[t.topic]
    const { kind, label } = spec
    let expr = spec.expr
    const past = t.past ?? 0
    const readsPlay = expr.includes('@')
    if (readsPlay) {
      if (!Number.isInteger(past) || past < 0 || past > 7)
        throw new Error('履歴は直近の1〜8手から選んでください。')
      expr = expr.replaceAll('@', String(past))
    }
    const exists = readsPlay ? 'get(48,' + past + ')>0 && ' : ''
    if (t.topic === 'twin' && ++twin > 1)
      throw new Error('双子素数の判定は1つのルールで1回までです。')
    if (kind === 'cards' && (t.value < 1 || t.value > 16383))
      throw new Error('「' + label + '」の札を1つ以上選んでください。')
    if (kind === 'suit' && (t.value < 1 || t.value > 4)) throw new Error('スートを選んでください。')
    if (kind === 'integer' && (t.value < (spec.min ?? 0) || t.value > (spec.max ?? 128)))
      throw new Error(
        '「' +
          label +
          '」は' +
          (spec.min ?? 0) +
          '〜' +
          (spec.max ?? 128) +
          'の整数を指定してください。',
      )
    if (kind === 'list' && !/^[A2-9TJQKX]{1,16}$/.test(t.cards))
      throw new Error('札の並びは A〜K、X を使って1〜16枚で指定してください。')
    let operand = String(t.value)
    if (t.key) {
      if (kind === 'switch' || kind === 'suit')
        throw new Error('この条件は待合室で変更できません。')
      const item: Param = {
        key: t.key,
        description: label,
        kind,
        default: kind === 'list' ? 0 : t.value,
      }
      if (kind === 'integer') {
        item.min = spec.min ?? 0
        item.max = spec.max ?? 128
      }
      if (kind === 'list') item.list = Array.from(t.cards).join(',')
      operand = 'param(' + params.length + ')'
      params.push(item)
    }
    if (kind === 'integer') {
      expr += ' ' + operators[t.op] + ' ' + operand
      if (t.topic === 'fieldValue') expr = 'get(3,0)>0 && !get(13,0) && get(22,0)>0 && ' + expr
      if (t.topic === 'number') expr = 'get(8, 0) > 0 && ' + expr
      return '(' + exists + expr + ')'
    }
    if (kind === 'list') {
      if (t.key) {
        used.add('sequence')
        expr = 'sequence(' + (params.length - 1) + ')'
      } else {
        const checks = Array.from(
          t.cards,
          (c, i) => 'get(1, ' + i + ') == ' + (ranks.indexOf(c) + 1),
        )
        expr = 'get(0, 0) == ' + t.cards.length + ' && ' + checks.join(' && ')
      }
    }
    for (const fn of [
      'unitsMismatch',
      'sameRank',
      'colorOnly',
      'fewest',
      'passing',
      'priorHas',
      'priorRepeat',
    ] as const) {
      if (expr.includes(fn + '(')) used.add(fn)
    }
    if (expr.includes('has(') || expr.includes('matching(')) used.add('has')
    if (expr.includes('matching(')) used.add('matching')
    if (expr.includes('flush(')) used.add('flush')
    const test = (t.op === 'ne' ? '!' : '') + '(' + expr.replace('$', operand) + ')'
    return exists ? '(' + exists + test + ')' : test
  }
  const rows = program.branches.map((b) => {
    if (!Array.isArray(b.terms) || b.terms.length < 1 || b.terms.length > 4)
      throw new Error('1つの分岐につき条件は1〜4件です。')
    if (program.onlyTable) {
      // The disabled inputs are still editable after importing this source.
      if (
        b.terms.some(
          (t) =>
            !Object.hasOwn(subjects, t.topic) ||
            !Object.hasOwn(operators, t.op) ||
            typeof t.key !== 'string' ||
            typeof t.cards !== 'string' ||
            !Number.isInteger(t.value),
        )
      )
        throw new Error('出し札の条件を確認してください。')
      decision(b.then)
      decision(program.otherwise)
      return ''
    }
    const checks = b.terms.map(condition).join(b.any ? ' || ' : ' && ')
    return '  if (' + checks + ') return ' + decision(b.then)
  })
  if (program.replaces && program.extra)
    throw new Error(
      '追加ドローを使うには、適用する場所を「基本ルールの判定後に追加」にしてください。',
    )
  const extra = program.extra ? effectCode(program.extra, params, condition) : ''
  const table = tableCode(program, params)
  if (program.lead) {
    if (program.replaces)
      throw new Error('次の場を始める人の指定は、基本ルールの判定後に追加してください。')
    table.push(leadCode(program.lead, params))
  }
  if (params.length > 8) throw new Error('待合室で変更できる項目は1つのルールで8個までです。')
  const invalid = validateParams(params)
  if (invalid) throw new Error(invalid)
  const code = [
    ...Array.from(used).map((k) => functions[k]),
    program.onlyTable
      ? 'export function rule(): i32 { return 0 }'
      : 'export function rule(): i32 {\n' +
        rows.join('\n') +
        '\n  return ' +
        decision(program.otherwise) +
        '\n}',
  ]
  code.push(...table)
  if (program.penalty >= 0)
    code.push('export function penalty(): i32 { return ' + program.penalty + ' }')
  if (extra) code.push(extra)
  const text = code.join('\n\n')
  const source = marker + JSON.stringify(program) + '\n' + text
  if (new TextEncoder().encode(source).length > 8192)
    throw new Error('ルールが長すぎます。条件を減らすか、別のルールに分けてください。')
  return { source, params, text, error: '' }
}

export function generateProgram(program: Program) {
  try {
    return generate(program)
  } catch (e) {
    return { source: '', params: [], text: '', error: (e as Error).message }
  }
}

// A shared source can be hand-written. The comment is only an editing hint.
// Open a form only when every byte of generated source is reproducible.
export function readProgram(source: string): Program | undefined {
  if (!source.startsWith(marker)) return
  try {
    const program = JSON.parse(source.slice(marker.length, source.indexOf('\n'))) as Program
    if (generate(program).source === source) return program
  } catch {
    /* Still readable in the code editor. */
  }
}

export function describeDecision(result: Decision) {
  const label = verdicts.find(([v]) => v === result.verdict)?.[1] ?? ''
  const actions =
    result.verdict < 2 ? effects.filter(([v]) => v & result.effects).map(([, name]) => name) : []
  return [label, ...actions].join('・')
}
export function describeTerm(t: Term) {
  const { label: topic, kind, expr } = subjects[t.topic]
  const label = (expr.includes('@') ? (t.past ?? 0) + 1 + '手前・' : '') + topic
  if (kind === 'integer') {
    return (
      label + 'が' + (t.value ?? '未設定') + { eq: '', gte: '以上', lte: '以下', ne: '以外' }[t.op]
    )
  }
  const selected = Array.from(ranks)
    .filter((_, i) => t.value & (1 << i))
    .join('・')
  const value =
    kind === 'cards'
      ? selected || '未選択'
      : kind === 'list'
        ? t.cards || '未入力'
        : kind === 'suit'
          ? ['', '♠', '♥', '♦', '♣'][t.value]
          : ''
  const prefix =
    kind === 'cards' && ['only', 'contains'].includes(t.topic)
      ? label.replace('選んだ札', value)
      : value
        ? label + 'が' + value
        : label
  return prefix + (t.op === 'ne' ? '以外' : '')
}
