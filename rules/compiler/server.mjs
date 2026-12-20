// Private, one-request Unix connections. The Rust server authenticates users,
// checks project sizes and validates the resulting modules before issuing IDs.
import { execFile } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { lstatSync, mkdirSync, readFileSync, unlinkSync } from 'node:fs'
import { createConnection, createServer } from 'node:net'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const rules = fileURLToPath(new URL('../', import.meta.url))
const worker = join(rules, 'compiler/worker.mjs')
const toolchain = createHash('sha256').update(process.version)
for (const path of [
  'package-lock.json',
  'compiler/worker.mjs',
  'compiler/compile.js',
  'compiler/wasm.js',
  'compiler/compile-bot.js',
  'bots/sdk.ts',
  '../frontend/src/rules/events/sdk.as',
]) {
  toolchain.update(
    createHash('sha256')
      .update(readFileSync(join(rules, path)))
      .digest(),
  )
}

function compile(input) {
  return new Promise((resolve) => {
    const child = execFile(
      process.execPath,
      [
        '--max-old-space-size=256',
        '--permission',
        '--allow-fs-read=' + join(rules, 'compiler'),
        '--allow-fs-read=' + join(rules, 'node_modules'),
        '--allow-fs-read=' + join(rules, 'package.json'),
        '--allow-fs-read=' + join(rules, 'bots/sdk.ts'),
        '--allow-fs-read=' + join(rules, '../frontend/src/rules/events/sdk.as'),
        worker,
      ],
      {
        cwd: rules,
        env: {},
        timeout: 10000,
        killSignal: 'SIGKILL',
        maxBuffer: 320 * 1024,
      },
      (err, stdout) => {
        if (!err) {
          try {
            return resolve(JSON.parse(stdout))
          } catch {
            /* No partial output is usable. */
          }
        }
        resolve({ error: 'ビルドに失敗しました。コードの大きさや処理時間を確認してください。' })
      },
    )
    child.stdin.on('error', () => {}) // Early worker termination closes the pipe.
    child.stdin.end(input)
  })
}

export async function listen(path) {
  mkdirSync(dirname(path), { recursive: true, mode: 0o700 })
  // A container killed during a build can leave its socket on the shared volume.
  if (lstatSync(path, { throwIfNoEntry: false })?.isSocket()) {
    const probe = createConnection(path)
    try {
      await once(probe, 'connect')
      throw Error('コンパイラは既に起動しています。')
    } catch (err) {
      if (err.code !== 'ECONNREFUSED') throw err
      unlinkSync(path)
    } finally {
      probe.destroy()
    }
  }
  const cache = new Map()
  let busy = false
  async function request(socket) {
    const chunks = []
    let size = 0
    for await (const chunk of socket) {
      size += chunk.length
      if (size > 160 * 1024) throw Error()
      chunks.push(chunk)
    }
    if (!size) throw Error()
    const input = Buffer.concat(chunks)
    const hash = toolchain.copy().update(input).digest('hex')
    const cached = cache.get(hash)
    if (cached && cached.until > Date.now()) return cached.output
    if (busy) return { error: 'ビルドが混み合っています。少し待ってからお試しください。' }
    busy = true
    try {
      const output = { hash, ...(await compile(input)) }
      if (!output.error) {
        if (cache.size >= 64) cache.delete(cache.keys().next().value)
        cache.set(hash, { output, until: Date.now() + 10 * 60_000 })
      }
      return output
    } finally {
      busy = false
    }
  }
  const server = createServer({ allowHalfOpen: true }, (socket) => {
    socket.setTimeout(13000, () => socket.destroy())
    socket.on('error', () => socket.destroy())
    request(socket)
      .then((output) => socket.end(JSON.stringify(output)))
      .catch(() => socket.destroy())
  })
  server.maxConnections = 4
  server.listen(path)
  await once(server, 'listening')
  const cleanup = setInterval(() => {
    for (const [key, item] of cache) if (item.until <= Date.now()) cache.delete(key)
  }, 60000)
  server.on('close', () => clearInterval(cleanup))
  return server
}

if (import.meta.main) {
  process.umask(0o077)
  const server = await listen(process.env.QK_COMPILER_SOCKET || 'data/compiler.sock')
  for (const signal of ['SIGINT', 'SIGTERM']) process.once(signal, () => server.close())
}
