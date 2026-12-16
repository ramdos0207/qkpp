import { loadEngine } from '../local'
import { compile } from './compile.js'
import sdk from './sdk.as?raw'

let engine: Awaited<ReturnType<typeof loadEngine>>
self.onmessage = async ({ data }) => {
  try {
    if (data.project) {
      const bundle = await compile(data.project.toml, data.project.sources, sdk)
      if (data.op === 'build') return self.postMessage({ result: bundle })
      engine = await loadEngine()
      data.bundle = bundle
      delete data.project
    }
    self.postMessage({ result: engine(data) })
  } catch (err) {
    self.postMessage({ error: (err as Error).message })
  }
}
