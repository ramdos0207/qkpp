import { compute } from '../numbers/compute'
import { type Module, type Param, preset, cardList, validateParams } from './types'
export const examples: { name: string; source: string; params: Param[]; test: string }[] = [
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
  const n = get(8, 0)
  if (n < 2 || n > 2147483645) return 128
  if (prime(n - 2) || prime(n + 2)) return 0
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
]

export interface Build {
  wasm: string
  hash: string
  prior: number
  flags: number
  setup: number
}

export async function build(
  source: string,
  params: Param[],
  sample: string,
  prev: string,
): Promise<Build> {
  const error = validateParams(params)
  if (error) throw new Error(error)
  const first = params.map((p) => params.find((q) => q.key === p.key)!)
  const lists = first.map((p) =>
    p.kind === 'list' ? cardList(p.key === 'deck' ? preset().deck + ',2*X' : (p.list ?? '')) : [],
  )
  if (new TextEncoder().encode(source).byteLength > 8192)
    throw new Error('ソースが長すぎます。8KiB以内にしてください。')
  const ranks = (str: string) => {
    const list = Array.from(str.trim().toUpperCase().replaceAll('1', 'A'), (c) =>
      '0A23456789TJQKX'.indexOf(c),
    )
    if (list.some((x) => x < 1) || list.length > 11 || (list.includes(14) && list.length > 1))
      throw new Error('A〜Kの札を11枚以内、またはXを1枚で試してください。')
    return list
  }
  const cards = ranks(sample),
    field = ranks(prev)
  if (!cards.length) throw new Error('テストで出す札を入力してください。')
  const n = cards[0] === 14 ? 0n : BigInt(cards.join('')),
    compare = BigInt(field.join(''))
  const { prime } = await compute<{ prime: boolean }>({ op: 'prime', input: n.toString() })
  const facts: Record<number, number | number[]> = {
    0: cards.length,
    1: cards,
    2: cards.map(() => 1),
    3: field.length,
    4: field.length ? (n > compare ? 1 : n < compare ? -1 : 0) : 0,
    7: 2,
    8: n > 2147483647n ? -1 : Number(n),
    9: prime ? 1 : n > 1n ? 4 : 0,
    12: Number(cards[0] === 14),
    13: Number(field[0] === 14),
    24: Number(field[0] === 14),
    16: [11, 11],
    18: 32,
    19: cards.length,
    20: 10,
    22: field.length === 0 ? 0 : compare > 2147483647n ? -1 : Number(compare),
  }
  return new Promise<Build>((resolve, reject) => {
    const worker = new Worker(new URL('./compile.worker.ts', import.meta.url), { type: 'module' })
    function stop() {
      clearTimeout(timer)
      worker.terminate()
    }
    const timer = setTimeout(() => {
      stop()
      reject(new Error('処理時間を超えました。ループを短くしてください。'))
    }, 15000)
    worker.onerror = () => {
      stop()
      reject(new Error('コンパイラを読み込めません。接続を確認して再試行してください。'))
    }
    worker.onmessage = ({ data }) => {
      stop()
      if (data.error) reject(new Error(data.error))
      else resolve(data)
    }
    worker.postMessage({
      source,
      facts,
      params: first.map((p, i) => (p.kind === 'list' ? lists[i].length : p.default)),
      lists,
    })
  })
}

export function describe(code: number): string {
  const verdict = code & 255
  if (verdict === 2) return '誤宣言'
  if (verdict !== 1) return '出せません'
  const effects = ['受理']
  for (const [i, effect] of [
    '場流し',
    '革命',
    '逆回り',
    '1人飛ばす',
    '連続手番',
    '終局',
  ].entries()) {
    if (code & (256 << i)) effects.push(effect)
  }
  return effects.join('・')
}

export function moduleOf(name: string, params: Param[], result: Build): Module {
  return { name, params, hash: result.hash, wasm: result.wasm }
}

export function describeSetup(code: number): string {
  const effects = []
  if (code & 1) effects.push('ドローなし')
  if (code & 2) effects.push('逆回り')
  if (code & 4) effects.push('2対2のチーム戦')
  const extra = (code >> 8) & 255
  const seat = '席' + ((code >> 16) + 1)
  if (code & 8) effects.push(seat + 'はジョーカーなし')
  if (code & 16) effects.push(seat + 'が先手')
  if (code & 32) effects.push('次の席に1枚渡せる')
  if (code & 64) effects.push('1枚捨てられる')
  if (extra) effects.push(seat + 'に' + extra + '枚追加')
  return effects.join('・')
}
