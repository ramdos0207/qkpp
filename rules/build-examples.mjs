// Only the checked-in examples are built here. Player-authored source is
// compiled locally in a disposable browser worker and never on the server.
import { createHash } from 'node:crypto'
import { readFile, writeFile } from 'node:fs/promises'
import asc from 'assemblyscript/asc'
import { compilerArgs, examples, imports } from '../frontend/src/rules/examples.js'

const output = new URL('../frontend/src/rules/builtins.json', import.meta.url)
const entries = []
for (const { name, source, params } of examples) {
  let bytes
  const result = await asc.main([...compilerArgs], {
    readFile: (path) => (path === 'rule.ts' ? imports + source : null),
    writeFile: (path, data) => {
      if (path === 'rule.wasm') bytes = Buffer.from(data)
    },
    listFiles: () => [],
  })
  if (result.error || !bytes?.length || bytes.length > 12288) {
    throw new Error(name + '\n' + result.stderr.toString())
  }
  const hash = createHash('sha256').update(bytes).digest('hex')
  entries.push({ name, params, hash, wasm: bytes.toString('base64') })
}
const generated = JSON.stringify(entries, null, 2) + '\n'
if (process.argv.includes('--check')) {
  if ((await readFile(output, 'utf8')) !== generated) {
    throw new Error('Run npm --prefix rules run build to refresh built-in examples.')
  }
} else {
  await writeFile(output, generated)
}
