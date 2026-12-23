import { defineConfig } from '@playwright/test'
import { availableParallelism } from 'node:os'

const isolated = process.env.QK_ISOLATE_ACCOUNTS === '1'
export default defineConfig({
  testDir: './tests',
  forbidOnly: !!process.env.CI,
  reporter: process.env.GITHUB_ACTIONS ? [['list'], ['github']] : undefined,
  timeout: 60000,
  expect: { timeout: 10000 },
  fullyParallel: isolated,
  workers: isolated ? Math.min(4, availableParallelism()) : 1,
  use: {
    headless: true,
    launchOptions: { executablePath: process.env.CHROME_PATH },
    viewport: { width: 1280, height: 860 },
    locale: 'ja-JP',
    screenshot: 'only-on-failure',
  },
})
