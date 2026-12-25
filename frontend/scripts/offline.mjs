import { relative, join } from 'node:path'
// Cache only build artifacts. User data and API responses never enter this cache.
import { createHash } from 'node:crypto'
import { readdir, readFile, rm, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'

const dir = fileURLToPath(new URL('../dist/', import.meta.url))
// Vite may have copied the obsolete generated binary from an older checkout.
await rm(join(dir, 'qk_engine.wasm'), { force: true })
const assets = (await readdir(dir, { recursive: true, withFileTypes: true }))
  .filter(
    (entry) =>
      entry.isFile() &&
      !entry.name.endsWith('.map') &&
      entry.name !== 'sw.js' &&
      !entry.name.endsWith('.woff') &&
      !entry.name.startsWith('asc-'),
  )
  .map((entry) => '/' + relative(dir, join(entry.parentPath, entry.name)).replaceAll('\\', '/'))
  .sort()

if (!assets.includes('/qk_math.wasm') || !assets.includes('/rust-copyright.html'))
  throw new Error('Run mise run --skip-tools wasm to build qk_math.wasm and copy the Rust notices.')
const hash = createHash('sha256')
// Cached responses include headers, even when the asset bytes haven't changed.
for (const config of ['../../deploy/nginx.conf', '../vite.config.ts'])
  hash.update(await readFile(new URL(config, import.meta.url)))
const integrity = {}
for (const file of assets) {
  const bytes = await readFile(dir + file)
  hash.update(file).update(bytes)
  integrity[file] = 'sha256-' + createHash('sha256').update(bytes).digest('base64')
}
const worker = await readFile(new URL('sw.js', import.meta.url), 'utf8')
const key = 'qkpp-' + hash.update(worker).digest('hex').slice(0, 16)
await writeFile(
  dir + 'sw.js',
  'const version=' +
    JSON.stringify(key) +
    ';\nconst integrity=' +
    JSON.stringify(integrity) +
    ';\n' +
    worker,
)
