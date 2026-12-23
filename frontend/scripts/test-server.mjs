import { execFileSync, spawn } from 'node:child_process'
import { listen } from '../../rules/compiler/server.mjs'
import { once } from 'node:events'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const ui = fileURLToPath(new URL('../', import.meta.url))

export async function withPreview(use, settings = {}) {
  const { preview } = await import('vite')
  const api = await startServer(settings)
  let server
  try {
    server = await preview({
      root: ui,
      preview: {
        host: '127.0.0.1',
        port: settings.QK_TRAQ_REDIRECT_URI
          ? Number(new URL(settings.QK_TRAQ_REDIRECT_URI).port)
          : 0,
        strictPort: true,
        proxy: { '/api': { target: api.origin, ws: true } },
      },
    })
    await use('http://127.0.0.1:' + server.httpServer.address().port)
  } finally {
    await api.stop()
    if (server) await server.close()
  }
}

// Use a fresh file store on loopback even if DATABASE_URL is configured.
export async function startServer(settings = {}) {
  // Parallel previews share Cargo's output path. Build the same executable
  // for every worker. Only the traQ tests supply a local issuer to the child.
  const testTraq = process.env.QK_ISOLATE_ACCOUNTS === '1' || settings.QK_TEST_TRAQ_PORT
  const built = execFileSync(
    'cargo',
    [
      'build',
      '--locked',
      '-p',
      'qk-server',
      '--message-format=json-render-diagnostics',
      ...(settings.QK_TEST_OFFSET_MS !== undefined ? ['--features', 'test-clock'] : []),
      ...(testTraq ? ['--features', 'test-traq'] : []),
    ],
    { cwd: ui, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 },
  )
  const binary = built
    .trim()
    .split('\n')
    .map((line) => JSON.parse(line))
    .find((m) => m.target?.name === 'qk-server' && m.executable)?.executable
  if (!binary) throw Error('qk-server のビルド結果がありません。')
  const dir = await mkdtemp(join(tmpdir(), 'qk-browser-'))
  const socket = join(dir, 'compiler.sock')
  const compiler = await listen(socket)
  const api = spawn(binary, [], {
    cwd: dir,
    env: {
      QK_COMPILER_SOCKET: socket,
      QK_BIND: '127.0.0.1:0',
      QK_DATA: join(dir, 'test.json'),
      ...settings,
    },
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  async function stop() {
    if (api.exitCode === null && api.signalCode === null) {
      api.kill('SIGTERM')
      await once(api, 'exit')
    }
    await new Promise((resolve) => compiler.close(resolve))
    await rm(dir, { recursive: true, force: true })
  }
  try {
    const [first] = await Promise.race([
      once(api.stdout, 'data', { signal: AbortSignal.timeout(15000) }),
      once(api, 'exit').then(() => {
        throw Error('テスト用のサーバーを起動できませんでした。')
      }),
    ])
    const backend = first.toString().match(/127\.0\.0\.1:\d+/)?.[0]
    if (!backend) throw Error('サーバーの接続先を取得できませんでした。')
    return { origin: 'http://' + backend, stop }
  } catch (error) {
    await stop()
    throw error
  }
}
