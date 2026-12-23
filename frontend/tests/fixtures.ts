import { test as base } from '@playwright/test'
import { withPreview } from '../scripts/test-server.mjs'

export { expect, type Browser, type Locator, type Page } from '@playwright/test'

// Keep concurrent workers out of each other's lobby, rate limits and compiler.
// A test that supplies its own baseURL (e.g. platform.spec.ts) needs no shared preview.
export const test = base.extend<{}, { previewURL: string }>({
  previewURL: [
    async ({}, use) => {
      if (process.env.QK_ISOLATE_ACCOUNTS === '1') await withPreview(use)
      else await use(process.env.QK_URL || 'http://127.0.0.1:5173')
    },
    { scope: 'worker', timeout: 120_000 },
  ],
  baseURL: async ({ previewURL }, use) => use(previewURL),
})
