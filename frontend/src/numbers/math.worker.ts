type Api = {
  prepare: (length: number) => number
  run: () => number
  result: () => number
  memory: WebAssembly.Memory
}

async function load() {
  const response = await fetch('/qk_math.wasm')
  if (!response.ok) throw new Error('Wasm')
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer())
  return instance.exports as Api
}

let math: Promise<Api> | undefined
const encoder = new TextEncoder()
const decoder = new TextDecoder()
self.onmessage = async ({ data: { id, request } }) => {
  try {
    const api = await (math ??= load())
    const bytes = encoder.encode(JSON.stringify(request))
    if (bytes.byteLength > 8192) {
      self.postMessage({ id, error: '入力が長すぎます。短くしてください。' })
      return
    }
    const ptr = api.prepare(bytes.byteLength)
    new Uint8Array(api.memory.buffer, ptr, bytes.byteLength).set(bytes)
    const count = api.run()
    const data = JSON.parse(decoder.decode(new Uint8Array(api.memory.buffer, api.result(), count)))
    self.postMessage({ id, data, error: data.error })
  } catch {
    math = undefined
    self.postMessage({ id, error: '計算用のデータを読めません。接続後に再読み込みしてください。' })
  }
}

export {}
