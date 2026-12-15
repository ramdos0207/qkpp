// The compiler and test VM only exist in a disposable worker. No host IO is
// provided to the compiler. Source is never executed as JavaScript.
import officialUrl from '../../../rules/official.wasm?url'

import { imports, compilerArgs } from './examples.js'
self.onmessage = async ({ data }) => {
  try {
    const { default: asc } = await import('assemblyscript/asc')
    let bytes: Uint8Array<ArrayBuffer> = new Uint8Array()
    const result = await asc.main([...compilerArgs], {
      readFile: (name) => (name === 'rule.ts' ? imports + data.source : null),
      writeFile: (name, content) => {
        if (name === 'rule.wasm' && typeof content !== 'string') bytes = new Uint8Array(content)
      },
      listFiles: () => [],
    })
    if (result.error)
      throw new Error(
        'コンパイルに失敗しました。先頭4行は組み込み宣言です。\n' +
          result.stderr.toString().slice(0, 2000),
      )
    if (!bytes.length || bytes.byteLength > 12288)
      throw new Error('Wasmを12KiB以下にしてください。')
    const hash = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)), (x) =>
      x.toString(16).padStart(2, '0'),
    ).join('')
    let facts = data.facts
    let params = [0, 1, 1, 1, 1]
    let calls = 0
    const qk = {
      get: (slot: number, i: number) =>
        Array.isArray(facts[slot]) ? (facts[slot][i] ?? 0) : (facts[slot] ?? 0),
      param: (i: number) => params[i] ?? 0,
      card: (i: number, j: number) => data.lists[i]?.[j] ?? 0,
      prime: (n: number) => {
        if (++calls > 64) throw new Error('primeの呼び出しは64回以内にしてください。')
        if (n < 2) return 0
        for (let i = 2; i * i <= n; i++) if (n % i === 0) return 0
        return 1
      },
    }
    const run = async (buffer: ArrayBuffer, fn = 'rule') => {
      calls = 0
      const { instance } = await WebAssembly.instantiate(buffer, { qk })
      const rule = instance.exports[fn]
      if (fn !== 'rule' && !rule) return 0
      if (typeof rule !== 'function')
        throw new Error('export function rule(): i32 を定義してください。')
      const value = rule()
      if (rule.length !== 0 || typeof value !== 'number' || !Number.isInteger(value))
        throw new Error(fn + ' の型を確認してください。')
      return value as number
    }
    const prior = await run(await (await fetch(officialUrl)).arrayBuffer())
    facts[25] = prior
    params = data.params
    const change = await run(bytes.buffer)
    if (change < 0 || change >= 32768 || ![0, 1, 2, 128].includes(change & 255))
      throw new Error('返り値が無効です。判定と効果の値を確認してください。')
    const flags =
      (change & 255 || prior & 255) | (change & 0x3f00) | (change & 16384 ? 0 : prior & 0x3f00)
    facts = { 7: 2, 20: 10, 26: 11 }
    const setup = await run(bytes.buffer, 'setup')
    if ((setup & ~0x7fffff7f) !== 0 || ((setup >> 8) & 255) > 54)
      throw new Error('setup の返り値を確認してください。')
    facts = {
      0: 11,
      3: data.facts[3],
      7: 2,
      13: data.facts[13],
      16: [11, 11],
      18: 32,
      20: 10,
      22: data.facts[22],
      24: data.facts[24],
    }
    const forbidden = await run(bytes.buffer, 'forbid')
    if ((forbidden & ~97) !== 0) throw new Error('forbid の返り値を確認してください。')
    const conceal = await run(bytes.buffer, 'conceal')
    facts[31] = -1
    const spectator = await run(bytes.buffer, 'conceal')
    if ([conceal, spectator].some((n) => n < 0 || (n & 248) !== 0))
      throw new Error('conceal の返り値を確認してください。')
    self.postMessage({
      wasm: btoa(String.fromCharCode(...bytes)),
      hash,
      flags,
      prior,
      setup,
      forbidden,
      conceal,
      spectator,
    })
  } catch (e) {
    self.postMessage({ error: (e as Error).message + '\nソースとテスト用の札を確認してください。' })
  }
}
