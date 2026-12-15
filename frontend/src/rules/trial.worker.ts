import { loadEngine } from './local'

let session: ReturnType<typeof loadEngine> | undefined
self.onmessage = async ({ data }) => {
  try {
    session ??= loadEngine()
    self.postMessage({ data: (await session)(data) })
  } catch (e) {
    self.postMessage({ error: (e as Error).message })
  }
}
