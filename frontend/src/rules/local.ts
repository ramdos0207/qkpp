// Typed ABI for the trusted Rust engine. Only Wasmi inside this binary
// executes user-provided rules. An imported rule is never instantiated by JS.
type Engine = {
  memory: WebAssembly.Memory
  qk_prepare(size: number): number
  qk_run(): number
  qk_result(): number
}

export async function loadEngine() {
  const source = await fetch('/qk_engine.wasm')
  if (!source.ok) throw new Error('対局エンジンを読み込めません。接続を確認してください。')
  const { instance } = await WebAssembly.instantiate(await source.arrayBuffer(), {})
  const engine = instance.exports as unknown as Engine
  return (command: unknown) => {
    const request = new TextEncoder().encode(JSON.stringify(command))
    if (request.length > 256 * 1024) throw new Error('入力が大きすぎます。設定を減らしてください。')
    const address = engine.qk_prepare(request.length)
    new Uint8Array(engine.memory.buffer, address, request.length).set(request)
    const length = engine.qk_run()
    const buffer = new Uint8Array(engine.memory.buffer, engine.qk_result(), length)
    const response = JSON.parse(new TextDecoder().decode(buffer))
    if (response.error) throw new Error(response.error)
    return response.data
  }
}
