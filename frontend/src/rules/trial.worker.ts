import { loadEngine } from './local'
import { follow } from './replay-trial'

let session: ReturnType<typeof loadEngine> | undefined
self.onmessage = async ({ data }) => {
  try {
    session ??= loadEngine()
    const run = await session
    self.postMessage({ data: data.op === 'follow' ? follow(run, data) : run(data) })
  } catch (e) {
    self.postMessage({ error: (e as Error).message })
  }
}
