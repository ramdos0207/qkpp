// The catalog build and the browser worker use the same single-file ABI.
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
  return btoa(data)
}
