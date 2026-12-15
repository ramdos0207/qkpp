// Run the built SPA against a fresh qk-server, even when a developer has a
// database configured or another instance listening on the default ports.
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { preview } from 'vite'

const ui = fileURLToPath(new URL('../', import.meta.url))
const fastMidnight = process.argv.includes('--midnight-fast')
const built = execFileSync(
  'cargo',
  [
    'build',
    '--locked',
    '-p',
    'qk-server',
    '--message-format=json-render-diagnostics',
    ...(fastMidnight ? ['--features', 'test-clock'] : []),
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
// Only the test server and the single Playwright page see this offset.
const offset = fastMidnight ? 86400000 - ((Date.now() + 9 * 3600000) % 86400000) - 25000 : 0
const clock = { QK_TEST_OFFSET_MS: String(offset) }
const api = spawn(binary, [], {
  cwd: dir,
  env: { QK_BIND: '127.0.0.1:0', QK_DATA: join(dir, 'test.json'), ...clock },
  stdio: ['ignore', 'pipe', 'inherit'],
})
let server
try {
  const [first] = await Promise.race([
    once(api.stdout, 'data', { signal: AbortSignal.timeout(15000) }),
    once(api, 'exit').then(() => {
      throw Error('テスト用のサーバーを起動できませんでした。')
    }),
  ])
  const backend = first.toString().match(/127\.0\.0\.1:\d+/)?.[0]
  if (!backend) throw Error('サーバーの接続先を取得できませんでした。')
  process.env.QK_BACKEND = 'http://' + backend
  server = await preview({ root: ui, preview: { host: '127.0.0.1', port: 0, strictPort: true } })
  const origin = 'http://127.0.0.1:' + server.httpServer.address().port
  const run = spawn(
    process.execPath,
    fastMidnight || process.argv.includes('--midnight')
      ? [join(ui, 'scripts', 'midnight.mjs')]
      : [
          join(ui, 'node_modules', '@playwright', 'test', 'cli.js'),
          'test',
          ...process.argv.slice(2),
        ],
    {
      cwd: ui,
      stdio: 'inherit',
      env: { ...process.env, QK_URL: origin, QK_EXPECT_PWA: '1', QK_PWA: '1', ...clock },
    },
  )
  const [status] = await once(run, 'exit')
  process.exitCode = status ?? 1
} finally {
  if (api.exitCode === null && api.signalCode === null) {
    api.kill('SIGTERM')
    await once(api, 'exit')
  }
  if (server) await server.close()
  await rm(dir, { recursive: true, force: true })
}
