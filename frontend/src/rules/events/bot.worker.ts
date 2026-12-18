import { compileBot } from './compile-bot.js'
import sdk from '../../../../rules/bots/sdk.ts?raw'

self.onmessage = async ({ data }) => {
  try {
    const wasm = await compileBot(data, sdk)
    self.postMessage({ wasm })
  } catch (error) {
    self.postMessage({ error: (error as Error).message })
  }
}
