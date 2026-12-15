// The compiler and test VM only exist in a disposable worker. No host IO is
// provided to the compiler. Source is never executed as JavaScript.
import officialUrl from '../../../rules/official.wasm?url'

const imports = `@external("qk","get") declare function get(slot: i32, index: i32): i32
@external("qk","param") declare function param(index: i32): i32
@external("qk","prime") declare function prime(n: i32): i32
`
self.onmessage = async ({ data }) => {
  try {
    const { default: asc } = await import('assemblyscript/asc')
    let bytes: Uint8Array<ArrayBuffer> = new Uint8Array()
    const result = await asc.main(
      [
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
      ],
      {
        readFile: (name) => (name === 'rule.ts' ? imports + data.source : null),
        writeFile: (name, content) => {
          if (name === 'rule.wasm' && typeof content !== 'string') bytes = new Uint8Array(content)
        },
        listFiles: () => [],
      },
    )
    if (result.error)
      throw new Error(
        'コンパイルに失敗しました。先頭3行は組み込み宣言です。\n' +
          result.stderr.toString().slice(0, 2000),
      )
    if (!bytes.length || bytes.byteLength > 12288)
      throw new Error('Wasmを12KiB以下にしてください。')
    const hash = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)), (x) =>
      x.toString(16).padStart(2, '0'),
    ).join('')
    const facts = data.facts
    let params = [0, 1, 1, 1, 1]
    let calls = 0
    const qk = {
      get: (slot: number, i: number) =>
        Array.isArray(facts[slot]) ? (facts[slot][i] ?? 0) : (facts[slot] ?? 0),
      param: (i: number) => params[i] ?? 0,
      prime: (n: number) => {
        if (++calls > 64) throw new Error('primeの呼び出しは64回以内にしてください。')
        if (n < 2) return 0
        for (let i = 2; i * i <= n; i++) if (n % i === 0) return 0
        return 1
      },
    }
    const run = async (buffer: ArrayBuffer) => {
      const { instance } = await WebAssembly.instantiate(buffer, { qk })
      const rule = instance.exports.rule
      if (typeof rule !== 'function')
        throw new Error('export function rule(): i32 を定義してください。')
      return rule() as number
    }
    const prior = await run(await (await fetch(officialUrl)).arrayBuffer())
    facts[25] = prior
    params = data.params
    const change = await run(bytes.buffer)
    if (change < 0 || change >= 16384 || ![0, 1, 2, 128].includes(change & 255))
      throw new Error('返り値が無効です。判定と効果の値を確認してください。')
    const flags = (change & 255 ? change : change | prior) | (prior & ~255)
    self.postMessage({ wasm: btoa(String.fromCharCode(...bytes)), hash, flags, prior })
  } catch (e) {
    self.postMessage({ error: (e as Error).message + '\nソースとテスト用の札を確認してください。' })
  }
}
