// The catalog build and the compiler service use the same single-file ABI.
import { versionedWasm } from './wasm.js'

export const BOT_SDK_VERSION = 1

export async function compileBot(source, sdk) {
  const { default: asc } = await import('assemblyscript/asc')
  let bytes
  const result = await asc.main(
    [
      'bot.ts',
      '--outFile',
      'bot.wasm',
      '--runtime',
      'stub',
      '--maximumMemory',
      '16',
      '--noColors',
      '--noUnsafe',
      '-O1',
    ],
    {
      readFile: (name) => (name === 'bot.ts' ? source : name === 'sdk.ts' ? sdk : null),
      listFiles: () => [],
      writeFile: (name, content) => {
        if (name === 'bot.wasm') bytes = content
      },
    },
  )
  if (result.error || !bytes) throw Error(result.stderr.toString().slice(0, 3000))
  return versionedWasm(bytes, 'qk.bot.sdk', BOT_SDK_VERSION)
}
