import { loadEngine } from '../local'
import { compile } from './compile.js'
import sdk from './sdk.as?raw'
import botSdk from '../../../../rules/bots/sdk.ts?raw'

let engine: Awaited<ReturnType<typeof loadEngine>>
self.onmessage = async ({ data }) => {
  try {
    if (data.project) {
      const bundle = await compile(data.project.toml, data.project.sources, sdk, botSdk)
      engine ??= await loadEngine()
      if (data.op === 'build') {
        engine({ op: 'events.validate', bundle })
        return self.postMessage({ result: bundle })
      }
      data.bundle = bundle
      delete data.project
    }
    self.postMessage({ result: engine(data) })
  } catch (err) {
    self.postMessage({ error: (err as Error).message })
  }
}
