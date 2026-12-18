import { compileBot } from './compile-bot.js'
import { loadEngine } from '../local'
import sdk from '../../../../rules/bots/sdk.ts?raw'

self.onmessage = async ({ data }) => {
  try {
    const wasm = await compileBot(data, sdk)
    const engine = await loadEngine()
    engine({ op: 'events.validateBot', wasm })
    self.postMessage({ wasm })
  } catch (error) {
    self.postMessage({ error: (error as Error).message })
  }
}
