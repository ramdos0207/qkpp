// The catalog build and the compiler service use the same single-file ABI.
export const BOT_SDK_VERSION = 2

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
  let data = ''
  for (const byte of bytes) data += String.fromCharCode(byte)
  // Custom section: id, payload length, ASCII name length, name, one version byte.
  // All three lengths fit in one unsigned LEB128 byte.
  const name = 'qk.bot.sdk'
  data +=
    String.fromCharCode(0, name.length + 2, name.length) +
    name +
    String.fromCharCode(BOT_SDK_VERSION)
  return btoa(data)
}
