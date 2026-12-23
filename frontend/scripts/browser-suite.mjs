// Playwright workers start isolated previews on demand in tests/fixtures.ts.
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { withPreview } from './test-server.mjs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const ui = fileURLToPath(new URL('../', import.meta.url))
async function run(args, env) {
  const child = spawn(process.execPath, args, {
    cwd: ui,
    stdio: 'inherit',
    env: { ...process.env, ...env },
  })
  const [status] = await once(child, 'exit')
  process.exitCode = status ?? 1
}

const fastMidnight = process.argv.includes('--midnight-fast')
if (fastMidnight || process.argv.includes('--midnight')) {
  // Only the test server and the single Playwright page see this offset.
  const offset = 86400000 - ((Date.now() + 9 * 3600000) % 86400000) - 25000
  const clock = fastMidnight ? { QK_TEST_OFFSET_MS: String(offset) } : {}
  await withPreview(
    (origin) => run([join(ui, 'scripts', 'midnight.mjs')], { QK_URL: origin, ...clock }),
    clock,
  )
} else {
  await run(
    [join(ui, 'node_modules', '@playwright', 'test', 'cli.js'), 'test', ...process.argv.slice(2)],
    { QK_EXPECT_PWA: '1', QK_PWA: '1', QK_ISOLATE_ACCOUNTS: '1' },
  )
}
