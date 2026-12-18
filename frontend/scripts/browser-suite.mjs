// Run the built SPA against a fresh qk-server, even when a developer has a
// database configured or another instance listening on the default ports.
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { withPreview } from './test-server.mjs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const ui = fileURLToPath(new URL('../', import.meta.url))
const fastMidnight = process.argv.includes('--midnight-fast')
// Only the test server and the single Playwright page see this offset.
const offset = fastMidnight ? 86400000 - ((Date.now() + 9 * 3600000) % 86400000) - 25000 : 0
const clock = fastMidnight ? { QK_TEST_OFFSET_MS: String(offset) } : {}
await withPreview(async (origin) => {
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
      env: {
        ...process.env,
        QK_URL: origin,
        QK_EXPECT_PWA: '1',
        QK_PWA: '1',
        QK_ISOLATE_ACCOUNTS: '1',
        ...clock,
      },
    },
  )
  const [status] = await once(run, 'exit')
  process.exitCode = status ?? 1
}, clock)
