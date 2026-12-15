// Keep the same sources and options in the browser editor and the
// prebuilt, offline-ready examples offered to room hosts.
export const imports = `@external("qk","get") declare function get(slot: i32, index: i32): i32
@external("qk","param") declare function param(index: i32): i32
@external("qk","prime") declare function prime(n: i32): i32
@external("qk","card") declare function card(index: i32, pos:i32): i32
@external("qk","primeOffset") declare function primeOffset(delta:i32): i32
`

export const compilerArgs = [
  'rule.ts',
  '--outFile',
  'rule.wasm',
  '-Oz',
  '--runtime',
  'stub',
  '--noAssert',
  '--noColors',
  '--noUnsafe',
  '--maximumMemory',
  '2',
]

/** @type {{name:string,source:string,params: import('./types').Param[], test:string}[]} */
export const examples = [
  {
    name: '出す枚数の上限',
    source: `export function rule(): i32 {
  return get(0, 0) > param(0) ? 128 : 0
}`,
    params: [
      {
        key: 'maxCards',
        kind: 'integer',
        description: '1回に出せる枚数',
        min: 1,
        max: 54,
        default: 3,
      },
    ],
    test: 'KJQJ',
  },
  {
    name: '末尾で場を流す',
    source: `export function rule(): i32 {
  const count = get(0, 0)
  const last = get(1, count - 1)
  return (param(0) & (1 << (last-1))) ? 256 : 0
}`,
    params: [{ key: 'ends', kind: 'cards', description: '最後の札で場流し', default: 64 }],
    test: '47',
  },
  {
    name: '双子素数縛り',
    source: `export function rule(): i32 {
  if ((get(9, 0) & 1) == 0) return 128
  if (primeOffset(-2) == 1 || primeOffset(2) == 1) return 0
  return 128
}`,
    params: [],
    test: '59',
  },
  {
    name: '偶数枚で逆回り',
    source: `export function rule(): i32 {
  return get(0, 0) % 2 == 0 ? 1024 : 0
}`,
    params: [],
    test: 'QK',
  },
  {
    name: '小さい数で返す',
    source: `export function rule(): i32 {
  if (get(3, 0) == 0 || get(12, 0)) return 0
  if (get(3, 0) != get(0, 0)) return 128
  if (get(4, 0) >= 0) return 128
  return (get(9, 0) & 1) ? 1 : 2
}`,
    params: [],
    test: '23',
  },
  {
    name: '2対2のチーム戦',
    source: `export function setup(): i32 {
  return 4
}

export function rule(): i32 {
  return 0
}`,
    params: [],
    test: 'QK',
  },
  {
    name: 'ハンデ戦',
    source: `export function setup(): i32 {
  const seat = param(0) - 1
  const extra = param(1)
  return (seat << 16) | (extra << 8) | (param(2) ? 8 : 0)
}

export function rule(): i32 {
  return 0
}`,
    params: [
      {
        key: 'seat',
        kind: 'integer',
        description: 'ハンデを受ける席',
        min: 1,
        max: 32768,
        default: 1,
      },
      { key: 'extra', kind: 'integer', description: '追加枚数', min: 0, max: 54, default: 2 },
      { key: 'noJoker', kind: 'boolean', description: 'ジョーカーを配らない', default: 1 },
    ],
    test: '47',
  },
  {
    name: 'ドローなし',
    source: `export function setup(): i32 {
  return 1
}

export function rule(): i32 {
  return 0
}`,
    params: [],
    test: 'A729',
  },
  {
    name: '回文縛り',
    source: `export function rule(): i32 {
  let n = get(8, 0)
  if (n < 0) return 128
  let reverse: i64 = 0
  while (n > 0) {
    reverse = reverse * 10 + n % 10
    n /= 10
  }
  return reverse == get(8, 0) ? 0 : 128
}

// 既知の回文の例をbotにも提案します。
export function suggest(): i32 {
  const i = get(27, 0)
  if (i == 0) return 0x131
  if (i == 1) return 0x797
  return 0
}`,
    params: [],
    test: 'A3A',
  },
  {
    name: '1枚渡す・捨てる',
    source: `export function setup(): i32 {
  return (param(0) ? 32 : 0) | (param(1) ? 64 : 0)
}

export function rule(): i32 {
  return 0
}`,
    params: [
      { key: 'give', kind: 'boolean', description: '次の席に1枚渡せる', default: 1 },
      { key: 'discard', kind: 'boolean', description: '1枚捨てられる', default: 1 },
    ],
    test: '47',
  },
  {
    name: '指定した並びで場流し',
    source: `export function rule(): i32 {
  const n = param(0)
  if (get(0, 0) != n) return 0
  for (let i = 0; i < n; i++) {
    if (get(1, i) != card(0, i)) return 0
  }
  return 256
}`,
    params: [
      {
        key: 'cutSequence',
        kind: 'list',
        description: '場を流す札の並び',
        default: 0,
        list: '2*A,3',
      },
    ],
    test: 'AA3',
  },
  {
    name: '前局の勝者にハンデ',
    source: `export function setup(): i32 {
  const winner = get(29, 0) - 1
  if (winner < 0) return 0
  return (winner << 16) | (param(0) << 8)
}

export function rule(): i32 {
  return 0
}`,
    params: [
      {
        key: 'winnerExtra',
        kind: 'integer',
        description: '前局の勝者に追加する枚数',
        default: 2,
        min: 0,
        max: 54,
      },
    ],
    test: 'QK',
  },
  {
    name: '残り枚数でドロー制限',
    source: `export function forbid(): i32 {
  // 手番の人の手札が上限以上ならドロー不可
  return get(0, 0) >= param(0) ? 1 : 0
}

export function rule(): i32 {
  return 0
}`,
    params: [
      {
        key: 'drawLimit',
        kind: 'integer',
        description: 'この枚数以上はドロー不可',
        default: 11,
        min: 1,
        max: 128,
      },
    ],
    test: 'QK',
  },
  {
    name: '2対2で味方の手札だけ公開',
    source: `export function setup(): i32 {
  return 4
}

// 待合室でオープン戦を有効にしてください。
export function conceal(): i32 {
  return 2
}

export function rule(): i32 {
  return 0
}`,
    params: [],
    test: 'QK',
  },
  {
    name: '観戦者には手札を伏せる',
    source: `export function conceal(): i32 {
  // 待合室でオープン戦を有効にしてください。
  return get(31, 0) < 0 ? 1 : 0
}

export function rule(): i32 {
  return 0
}`,
    params: [],
    test: 'QK',
  },
  {
    name: '連続ジョーカー制限',
    source: `export function rule(): i32 {
  if (get(12, 0) && get(24, 0) >= param(0)) return 128
  return 0
}`,
    params: [
      {
        key: 'singleX',
        kind: 'integer',
        description: '連続で1枚出しできる回数',
        default: 2,
        min: 0,
        max: 54,
      },
    ],
    test: 'X',
  },
  {
    name: '同じ数字かスートで返す',
    source: `function matches(index: i32): bool {
  if (get(3, 0) == 0) return true
  const r = get(1, index)
  const suit = get(2, index)
  // Xは何にでも重ねられ、Xの上には何でも出せます。
  if (r == 14 || get(32, 0) == 14) return true
  return r == get(32, 0) || (suit != 0 && suit == get(33, 0))
}

export function rule(): i32 {
  if (get(0, 0) != 1 || get(11, 0) || !matches(0)) return 128
  return 1 | 16384
}

export function suggestIndices(): i32 {
  let left = get(27, 0)
  for (let i = 0; i < min(255, get(0, 0)); ++i) {
    if (matches(i) && left-- == 0) return i + 1
  }
  return 0
}`,
    params: [],
    test: '4',
  },
  {
    name: '誤宣言で半分引く',
    source: `export function rule(): i32 {
  return 0
}

export function penalty(): i32 {
  // それまでのペナルティを半分にし、小数点以下を切り上げます。
  return min(54, (get(47, 0) + 1) / 2)
}`,
    params: [],
    test: '468',
  },
  {
    name: '札を選んで特殊効果',
    source: `function selected(i: i32): bool {
  return (param(0) & (1 << (get(1, i) - 1))) != 0
}

export function rule(): i32 {
  const n = get(0, 0)
  const where = param(1)
  const effect = param(2) << 8
  if (where == 1) return selected(0) ? effect : 0
  if (where == 2) return selected(n - 1) ? effect : 0
  for (let i = 0; i < n; ++i) {
    if (where == 0 && selected(i)) return effect
    if (where == 3 && !selected(i)) return 0
  }
  return where == 3 ? effect : 0
}`,
    params: [
      { key: 'effectCards', kind: 'cards', description: '効果を付ける札', default: 16 },
      {
        key: 'effectAt',
        kind: 'choice',
        description: '札の位置',
        default: 0,
        options: ['1枚でも含む', '先頭', '末尾', '全部が指定の札'],
      },
      {
        key: 'effectFlags',
        kind: 'multiple',
        description: '受理したときの効果',
        default: 8,
        options: ['場流し', '革命', '逆回り', '1人飛ばす', '連続手番', '終局'],
      },
    ],
    test: '53',
  },
  {
    name: '倍数で特殊役',
    source: `// 進数とジョーカーの宣言を使い、長い数も余りだけを計算します。
function multiple(divisor: i32): bool {
  let remainder = 0, joker = 0
  const base = get(20, 0)
  for (let i = 0; i < get(0, 0); ++i) {
    let rank = get(1, i)
    if (rank == 14) rank = get(15, joker++)
    let scale = base
    while (scale <= rank) scale *= base
    remainder = (remainder * scale + rank) % divisor
  }
  return remainder == 0
}

export function rule(): i32 {
  // 式や1枚のXには適用しません。枚数と大小の制限は残します。
  if (get(11, 0) || !get(9, 0) || (get(25, 0) & 255) >= 128) return 0
  return multiple(param(0)) ? (1 | (param(1) << 8)) : 0
}`,
    params: [
      {
        key: 'specialDivisor',
        kind: 'integer',
        description: '特殊役を認める倍数',
        default: 37,
        min: 2,
        max: 1000000,
      },
      {
        key: 'divisorEffect',
        kind: 'multiple',
        description: '倍数の効果',
        default: 1,
        options: ['場流し', '革命', '逆回り', '1人飛ばす', '連続手番', '終局'],
      },
    ],
    test: 'AAA',
  },
  {
    name: 'スートをそろえて返す',
    source: `function matches(i: i32): bool {
  const a = get(2, i), b = get(33, i)
  if (param(1) && (get(1, i) == 14 || get(32, i) == 14)) return true
  if (a == 0 || b == 0) return false
  if (param(0) == 2) return (a == 2 || a == 3) == (b == 2 || b == 3)
  return a == b
}

export function rule(): i32 {
  if (get(3, 0) == 0) return 0
  if (get(0, 0) != get(3, 0)) return 128
  if (param(0) == 0) return matches(0) ? 0 : 128
  for (let i = 0; i < get(0, 0); i++) {
    if (!matches(i)) return 128
  }
  return 0
}`,
    params: [
      {
        key: 'suitMatch',
        kind: 'choice',
        description: '場の札とそろえるもの',
        default: 0,
        options: ['先頭のスート', '1枚ずつ同じスート', '1枚ずつ同じ色（赤・黒）'],
      },
      {
        key: 'suitWild',
        kind: 'boolean',
        description: 'Xはどのスートにも合わせられる',
        default: 1,
      },
    ],
    test: 'QK',
  },
  {
    name: '素数の桁数制限',
    source: `export function rule(): i32 {
  if (!(get(9, 0) & 1)) return 0
  let digits = 0, joker = 0
  const base = get(20, 0)
  for (let i = 0; i < get(0, 0); ++i) {
    let rank = get(1, i)
    if (rank == 14) rank = get(15, joker++)
    digits++
    while (rank >= base) {
      rank /= base
      digits++
    }
  }
  return digits > param(0) ? 128 : 0
}`,
    params: [
      {
        key: 'primeDigits',
        kind: 'integer',
        description: '素数の最大桁数',
        min: 1,
        max: 512,
        default: 3,
      },
    ],
    test: 'QK',
  },
  {
    name: '同じマークで縛り',
    source: `// 同じ場で、指定した回数だけ先頭のスートや色がそろうと縛りになります。
function mark(suit: i32): i32 {
  if (!param(0) || !suit) return suit
  return suit == 2 || suit == 3 ? 1 : 2
}

export function rule(): i32 {
  if (!get(3, 0)) return 0
  const required = mark(get(52, 0))
  if (!required) return 0
  for (let k = 0; k < param(1); k++) {
    if (get(50, k) != 0 || mark(get(52, k << 16)) != required) return 0
  }
  if (param(2) && get(1, 0) == 14) return 0
  return mark(get(2, 0)) == required ? 0 : 128
}`,
    params: [
      {
        key: 'lockMark',
        kind: 'choice',
        description: '先頭でそろえるもの',
        default: 0,
        options: ['同じスート', '同じ色（赤・黒）'],
      },
      {
        key: 'lockAfter',
        kind: 'integer',
        description: '縛りを始める連続回数',
        min: 2,
        max: 8,
        default: 2,
      },
      { key: 'lockWild', kind: 'boolean', description: '先頭のXを許可', default: 1 },
    ],
    test: '7',
  },
  {
    name: '一手だけ札を禁止',
    source: `// 直前にJを含む札が出たら、その次に出す札だけに制限を付けます。
// 間にパスやドローがあっても、最後に受理された手を参照します。
export function rule(): i32 {
  if (!param(2) && get(50, 0)) return 0
  let active = false
  for (let i = 0; i < get(48, 0); i++) {
    if (param(0) & (1 << (get(51, i) - 1))) active = true
  }
  if (active) {
    for (let i = 0; i < get(0, 0); i++) {
      if (param(1) & (1 << (get(1, i) - 1))) return 128
    }
  }
  return 0
}`,
    params: [
      { key: 'blockTrigger', kind: 'cards', description: '禁止を始める札', default: 1024 },
      { key: 'blockNext', kind: 'cards', description: '次の手で使えない札', default: 7168 },
      { key: 'blockCarry', kind: 'boolean', description: '場が流れても有効', default: 0 },
    ],
    test: 'QK',
  },
  {
    name: '前の場の札を封じる',
    source: `// 新しい場を開く1手だけ、前の場の最後の札と同じランクを禁止します。
export function rule(): i32 {
  if (get(3, 0) || get(50, 0) != 1) return 0
  if (param(1) && get(19, 0) == get(16, get(6, 0))) return 0
  const n = get(48, 0)
  let mask = 0
  for (let i = 0; i < n; i++) {
    if (param(0) == 0 && i != 0) continue
    if (param(0) == 1 && i != n - 1) continue
    mask |= 1 << get(51, i)
  }
  for (let i = 0; i < get(0, 0); i++) {
    if (mask & (1 << get(1, i))) return 128
  }
  return 0
}`,
    params: [
      {
        key: 'sealPart',
        kind: 'choice',
        description: '前の場の最後の手で参照する札',
        default: 2,
        options: ['先頭だけ', '末尾だけ', '含まれるすべての種類'],
      },
      { key: 'sealFinish', kind: 'boolean', description: '手札を全部出すときは許可', default: 1 },
    ],
    test: '5',
  },
  {
    name: '次の人が2枚引く',
    source: `export function rule(): i32 { return 0 }

// 席番号に1を足して上位に置き、下位8ビットに枚数を入れます。
function target(seat: i32): i32 {
  if (seat < 0 || seat == get(6, 0)) return 0
  const status = get(38, seat)
  if (status != 0 && status != -1) return 0
  return ((seat + 1) << 8) | param(1)
}

export function drawFor(): i32 {
  let active = false
  for (let i = 0; i < get(0, 0); i++) {
    if (param(0) & (1 << (get(1, i) - 1))) active = true
  }
  if (!active) return 0
  if (param(2) == 2) return target(get(35, 0) - 1)
  const reverse = get(36, 0) ^ ((get(25, 0) >> 10) & 1) ^ param(2)
  const n = get(7, 0)
  for (let i = 1; i < n; i++) {
    const found = target((get(6, 0) + (reverse ? n - i : i)) % n)
    if (found) return found
  }
  return 0
}`,
    params: [
      { key: 'drawTrigger', kind: 'cards', description: '出し札に含める札', default: 2 },
      {
        key: 'drawAmount',
        kind: 'integer',
        description: '引く枚数',
        min: 1,
        max: 4,
        default: 2,
      },
      {
        key: 'drawSeat',
        kind: 'choice',
        description: '引く人',
        default: 0,
        options: ['次の席', '前の席', '場の札を出した人'],
      },
    ],
    test: '2',
  },
  {
    name: '場流し後の先手を変更',
    source: `export function rule(): i32 { return 0 }

// 場が流れるときだけ呼ばれます。返す値は席番号＋1です。
export function lead(): i32 {
  const instant=get(28,2)
  if ((param(0)==1 && !instant) || (param(0)==2 && instant)) return 0
  const target=param(1)
  if (target==0) return get(28,1)
  if (target==3) return -1
  const size=get(7,0)
  const start=get(28,0)-1
  const dir=get(36,0) ? -1 : 1
  let best=start
  for (let k=1;k<size;k++) {
    const j=(start+size+k*dir)%size
    const status=get(38,j)
    if (status!=0 && status!=-1) continue
    if (target==1 ? get(16,j)<get(16,best) : get(16,j)>get(16,best)) best=j
  }
  return best+1
}`,
    params: [
      {
        key: 'leadWhen',
        kind: 'choice',
        description: '先手を変更するタイミング',
        default: 2,
        options: ['毎回', '即時の場流しだけ', 'パスなどで流れたときだけ'],
      },
      {
        key: 'leadBy',
        kind: 'choice',
        description: '次の場を始める人',
        default: 0,
        options: [
          '最後に出した人の次の人',
          '手札が一番少ない人',
          '手札が一番多い人',
          '通常の先手に戻す',
        ],
      },
    ],
    test: '57',
  },
]
