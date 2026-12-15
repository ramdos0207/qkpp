import builtins from './builtins.json'
import { preset, withModules, type Module, type Preset, type Settings } from './types'

export type Starter = {
  name: string
  description: string
  seats: number
  settings: Settings
  examples: [play: string, field: string, expect: string][]
}

function settings(
  base: Preset,
  changes: Partial<Settings>,
  names: string[],
  overrides: Record<string, number> = {},
) {
  const modules = names.map((name) => (builtins as Module[]).find((m) => m.name === name)!)
  const result = withModules({ ...preset(base), ...changes }, modules)
  result.params = { ...result.params, ...overrides }
  return result
}

// The same settings are copied into the room, rule editor and local game.
// No separate rule logic or special identifiers are needed when playing.
export const starters: Starter[] = [
  {
    name: '2枚までの素数大富豪',
    description:
      '6枚ずつ配り、場に出すのは1枚か2枚。7で終わる手で場を流します。式の右辺の札は枚数に含みません。',
    seats: 2,
    settings: settings('beginner', { handSize: 6 }, ['出す枚数の上限', '末尾で場を流す'], {
      maxCards: 2,
    }),
    examples: [
      ['47', '', 'cut'],
      ['QK', '', 'accept'],
      ['6=2*3', '', 'accept'],
      ['A3A', '', 'reject'],
    ],
  },
  {
    name: '37の倍数で場流し',
    description:
      '素数は3桁まで。AAAや222など、37の倍数は桁数にかかわらず式なしで出せて、場を流せます。',
    seats: 2,
    settings: settings('standard', {}, ['倍数で特殊役', '素数の桁数制限']),
    examples: [
      ['AAA', '', 'cut'],
      ['222', '', 'cut'],
      ['X44|X=4', '', 'cut'],
      ['QK', '', 'reject'],
    ],
  },
  {
    name: '合成数で勝負',
    description:
      '8枚配りで3枚まで出せます。合成数は式なしで出せます。59は誤宣言、57は普通の合成数です。',
    seats: 2,
    settings: settings(
      'extended',
      { allow: ['composite'], factors: false, cut57: false, revolution1729: false, handSize: 8 },
      ['出す枚数の上限'],
    ),
    examples: [
      ['6', '', 'accept'],
      ['57', '', 'accept'],
      ['59', '', 'penalty'],
      ['A729', '', 'reject'],
    ],
  },
  {
    name: '14進数で素数探し',
    description:
      'TからKまでの札も1桁として数え、素数は3桁まで。A3は10進数の17、KJは193になります。',
    seats: 2,
    settings: settings('extended', { base: 14, handSize: 8 }, ['素数の桁数制限']),
    examples: [
      ['A3', '', 'accept'],
      ['KJ', '', 'accept'],
      ['A5', '', 'accept'],
      ['A6', '', 'penalty'],
    ],
  },
  {
    name: '絵札と10だけ',
    description:
      'T・J・Q・Kだけで6枚ずつ配ります。毎手番、2枚以上あれば1枚捨てられます。JやKの1枚出しも活用しましょう。',
    seats: 2,
    settings: settings(
      'standard',
      { deck: '4*T,4*J,4*Q,4*K', handSize: 6, jokers: 0 },
      ['1枚渡す・捨てる'],
      { give: 0 },
    ),
    examples: [
      ['J', '', 'accept'],
      ['K', 'J', 'accept'],
      ['QK', '', 'accept'],
      ['KJQJ', '', 'accept'],
    ],
  },
  {
    name: '数字かスートを合わせる',
    description:
      '7枚配り。場と数字かスートが同じ札を1枚出します。Xはどの札にも出せて、Xの上には何でも出せます。',
    seats: 3,
    settings: settings(
      'extended',
      { handSize: 7, factors: false, cut57: false, revolution1729: false },
      ['同じ数字かスートで返す'],
    ),
    examples: [
      ['4h', '4s', 'accept'],
      ['6d', '7d', 'accept'],
      ['5h', '4s', 'reject'],
      ['X', '9d', 'accept'],
    ],
  },
  {
    name: '味方と手札を見せ合う2対2',
    description:
      '対面同士で組み、味方だけに手札を見せます。7で終わる手で場流し。どちらか1人が上がれば勝利です。',
    seats: 4,
    settings: settings('standard', { openHands: true }, [
      '2対2で味方の手札だけ公開',
      '末尾で場を流す',
    ]),
    examples: [
      ['47', '', 'cut'],
      ['QK', '', 'accept'],
      ['57', '', 'cut'],
      ['A729', '', 'flip'],
    ],
  },
  {
    name: '5飛ばしと色縛り',
    description:
      '普通の大富豪で、赤と黒を1枚ずつ場と同じ順にそろえて返します。5を含む手で1人飛ばします。',
    seats: 4,
    settings: settings('classic', {}, ['札を選んで特殊効果', 'スートをそろえて返す'], {
      suitMatch: 2,
    }),
    examples: [
      ['5d', '4h', 'skip'],
      ['5c', '4h', 'reject'],
      ['8', '', 'cut'],
      ['3s', 'X', 'cut'],
    ],
  },
  {
    name: '前局の勝者にハンデ',
    description:
      '前局で勝った人に2枚多く配ります。誤宣言で引く枚数は全員半分にして端数を切り上げます。',
    seats: 2,
    settings: settings('standard', {}, ['前局の勝者にハンデ', '誤宣言で半分引く']),
    examples: [
      ['46', '', 'penalty'],
      ['468', '', 'penalty'],
      ['6=2*5', '', 'penalty'],
      ['6=2*3', '', 'accept'],
    ],
  },
  {
    name: 'パスで流れたら交代',
    description:
      '全員が返せずに流れたら、最後に札を出した人の次の人から始めます。57やXを1枚出したときは、そのまま続けて出せます。',
    seats: 3,
    settings: settings('standard', {}, ['場流し後の先手を変更']),
    examples: [
      ['57', '', 'cut'],
      ['X', '', 'cut'],
      ['QK', '23', 'accept'],
    ],
  },
]
