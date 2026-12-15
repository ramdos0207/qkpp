import { compute } from '../numbers/compute'
import { type Module, type Param, preset, cardList, validateParams } from './types'
export { examples } from './examples.js'

export interface Build {
  wasm: string
  hash: string
  prior: number
  flags: number
  setup: number
  forbidden: number
  conceal: number
  spectator: number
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

export function describeRestriction(code: number): string {
  const list = []
  if (code & 1) list.push('ドロー')
  if (code & 32) list.push('渡す')
  if (code & 64) list.push('捨てる')
  return list.join('・') + '不可'
}

export function describeConceal(code: number): string {
  const list = []
  if (code & 1) return '他の席の手札をすべて伏せる'
  if (code & 2) list.push('味方以外')
  if (code & 4) list.push('手番の人')
  if (code >> 8) list.push('席' + (code >> 8))
  return list.join('・') + 'の手札を伏せる'
}
