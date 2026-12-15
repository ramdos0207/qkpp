import { type DrawEffect, type Module, type Param, type SystemRule, validateParams } from './types'
import type { sample } from './samples'
export { examples } from './examples.js'

export interface Reading {
  reads?: string[]
  readsTruncated?: boolean
}
export interface PartStep extends DrawEffect, Reading {
  id?: SystemRule
  module?: number
  before: number
  after: number
  skipped?: boolean
  reason?: string
  penalty?: number
}

export interface Build extends DrawEffect {
  hookReads?: (Reading & { hook: string; module?: number })[]
  replaces?: SystemRule
  policy?: number | null
  trace?: PartStep[]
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
  turn: ReturnType<typeof sample>,
  players: number,
  replaces?: SystemRule,
): Promise<Build> {
  const error = validateParams(params)
  if (error) throw new Error(error)
  if (new TextEncoder().encode(source).byteLength > 8192)
    throw new Error('ソースが長すぎます。8KiB以内にしてください。')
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
    worker.postMessage({ source, turn, players, params, replaces })
  })
}

export function describe(code: number): string {
  const verdict = code & 255
  if (verdict === 2) {
    const penalty = (code >>> 21) & 255
    return penalty ? '誤宣言・' + (penalty - 1) + '枚' : '誤宣言'
  }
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
  return {
    name,
    params,
    hash: result.hash,
    wasm: result.wasm,
    ...(result.replaces ? { replaces: result.replaces } : {}),
  }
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
