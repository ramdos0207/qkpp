import { loadEngine } from '../local'
import { compile } from './compile.js'
import { compileBot } from './compile-bot.js'
import { playSeries, strategy } from './trial-bots'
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
      const { players, seed, viewer, bots, referenceSource, series } = data
      const first = engine({
        op: 'events.start',
        bundle,
        players,
        seed,
        viewer,
        bots,
        batch: !!series,
      })
      if (referenceSource !== undefined) {
        try {
          const wasm =
            'botWasm' in bundle && strategy(data.project) === referenceSource
              ? bundle.botWasm
              : await compileBot(referenceSource, botSdk)
          engine({ op: 'events.reference', wasm })
        } catch (err) {
          throw Error('比較用botの戦略を確認してください。\n' + (err as Error).message)
        }
      }
      if (series) {
        playSeries(engine, first, series, (progress) => self.postMessage({ progress }))
        return self.postMessage({ result: true })
      }
      return self.postMessage({ result: first })
    }
    self.postMessage({ result: engine(data) })
  } catch (err) {
    self.postMessage({ error: (err as Error).message })
  }
}
