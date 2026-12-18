import { compile } from './compile.js'
import { compileBot } from './compile-bot.js'
import { strategy } from './trial-bots'
import sdk from './sdk.as?raw'
import botSdk from '../../../../rules/bots/sdk.ts?raw'

// Only compile the author's source here. Validation and play run on the server.
self.onmessage = async ({ data }) => {
  try {
    const { project, referenceSource } = data
    const bundle = await compile(project.toml, project.sources, sdk, botSdk)
    let reference: string | undefined
    if (referenceSource !== undefined) {
      try {
        reference =
          'botWasm' in bundle &&
          typeof bundle.botWasm === 'string' &&
          strategy(project) === referenceSource
            ? bundle.botWasm
            : await compileBot(referenceSource, botSdk)
      } catch (err) {
        throw Error('比較用botの戦略を確認してください。\n' + (err as Error).message)
      }
    }
    self.postMessage({ result: { bundle, reference } })
  } catch (err) {
    self.postMessage({ error: (err as Error).message })
  }
}
