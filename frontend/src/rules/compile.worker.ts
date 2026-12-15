// The compiler and test VM only exist in a disposable worker. No host IO is
// provided to the compiler. Source is never executed as JavaScript.
import { loadEngine } from './local'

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
        `コンパイルに失敗しました。先頭${imports.trim().split('\n').length}行は組み込み宣言です。\n` +
          result.stderr.toString().slice(0, 2000),
      )
    if (!bytes.length || bytes.byteLength > 12288)
      throw new Error('Wasmを12KiB以下にしてください。')
    const hash = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)), (x) =>
      x.toString(16).padStart(2, '0'),
    ).join('')
    const module = {
      name: '試し判定',
      wasm: btoa(String.fromCharCode(...bytes)),
      hash,
      params: data.params,
      replaces: data.replaces,
    }
    const engine = await loadEngine()
    const outcome = engine({
      op: 'inspectTurn',
      module,
      sample: data.turn,
      players: data.players,
      trace: true,
    })
    self.postMessage({ wasm: module.wasm, hash, replaces: data.replaces, ...outcome })
  } catch (e) {
    self.postMessage({ error: (e as Error).message + '\nソースとテスト用の札を確認してください。' })
  }
}
