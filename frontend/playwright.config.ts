import { defineConfig } from '@playwright/test'
export default defineConfig({
  testDir: './tests',
  forbidOnly: !!process.env.CI,
  reporter: process.env.GITHUB_ACTIONS ? [['list'], ['github']] : undefined,
  timeout: 60000,
  expect: { timeout: 10000 },
  workers: 1,
  use: {
    baseURL: process.env.QK_URL || 'http://127.0.0.1:5173',
    headless: true,
    launchOptions: { executablePath: process.env.CHROME_PATH },
    viewport: { width: 1280, height: 860 },
    locale: 'ja-JP',
    screenshot: 'only-on-failure',
  },
})
