import { test as base } from '@playwright/test'
import { withPreview } from '../scripts/test-server.mjs'

export { expect, type Browser, type Locator, type Page } from '@playwright/test'
import { expect, type Page } from '@playwright/test'

export async function checkWidths(
  page: Page,
  widths: number[] = [360, 767, 768, 1280],
  height = 800,
) {
  for (const width of widths) {
    await page.setViewportSize({ width, height })
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    )
    expect(overflow, `overflow at ${width}px`).toBeLessThanOrEqual(1)
  }
}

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
