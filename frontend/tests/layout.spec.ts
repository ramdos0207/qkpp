import { pageEnabled } from '../src/features'
import { requireFeatures, flags } from './features'
import { test, expect } from './fixtures'
import AxeBuilder from '@axe-core/playwright'

const enabledPaths = [
  '',
  'licenses',
  'play',
  'play/templates',
  'math',
  'math/lookup/1213',
  'math/live',
  'stats',
  'stats/sky',
  'stats/primes',
  'stats/triples',
  'stats/quads',
  'stats/numbers',
  'stats/leaders',
  'stats/awards',
  'stats/certificate',
  'learn',
  'learn/tutorial',
  'learn/puzzles',
  'learn/puzzles/cut',
  'learn/editor',
  'learn/solo',
  'learn/daily',
  'learn/time',
  'settings',
  'settings/display',
  'guide/review',
  'guide/book',
  'guide/assemblyscript',
  'guide/bot-sdk',
  'bots',
  'rules',
  'rules/compose/standard/v1',
  'rules/compose/minimal',
  'history',
  'history/all',
  'events',
  'clubs',
  'feedback',
  'user/login',
  'user/login/email',
  'user/register',
  'user/search',
  'notices',
].filter((path) => pageEnabled(path, flags))

// Fail on typos and disabled routes instead of passing an empty audit.
const selection = process.env.QK_LAYOUT_PATHS
const paths =
  selection?.split(',').map((route) => {
    const path = route.trim().replace(/^\//, '')
    if (!route.trim() || !enabledPaths.includes(path))
      throw new Error(`Unknown or disabled layout route: ${route} (check VITE_FEATURES)`)
    return path
  }) ?? enabledPaths

for (const [width, textSize, theme] of [
  [360, 100, 'light'],
  [768, 100, 'dark'],
  [360, 140, 'dark'],
  [768, 140, 'light'],
  [1280, 100, 'light'],
] as const) {
  const scope = selection ?? 'site-wide'
  test(`${scope} accessibility at ${width}px and ${textSize}% (${theme})`, async ({ page }) => {
    test.setTimeout(180000)
    await page.setViewportSize({ width, height: 820 })
    await page.addInitScript((data) => localStorage.setItem('qk.v1.prefs', JSON.stringify(data)), {
      textSize,
      theme,
    })
    const issues = new Set<string>()
    page.on('pageerror', (error) => issues.add('Runtime error: ' + error.message))
    for (const path of paths) {
      await page.goto('/#/' + path)
      if (path === 'feedback') {
        await expect(page.getByRole('dialog', { name: 'フィードバック' })).toBeVisible()
      }
      // Allow hash navigation to replace the previous heading before measuring.
      await page.evaluate(() => new Promise(requestAnimationFrame))
      const heading = page.locator('main h1').first()
      await heading.waitFor()
      await expect(heading).not.toHaveText('ページが見つかりません')
      await page.evaluate(() => document.fonts.ready)
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
      if (await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)) {
        const parts = await page.evaluate(() =>
          [...document.querySelectorAll('body *')]
            .filter(
              (el) =>
                el.getBoundingClientRect().right > innerWidth + 1 && !el.closest('svg,.scroll'),
            )
            .slice(0, 4)
            .map((el) => [el.tagName, el.className, el.getBoundingClientRect().right.toFixed(1)]),
        )
        issues.add(path + ' ' + JSON.stringify(parts))
      }
      if (textSize === 100 && width !== 1280) {
        const results = await new AxeBuilder({ page })
          .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'])
          .analyze()
        for (const issue of results.violations) {
          const nodes = issue.nodes
            .slice(0, 2)
            .map((n) => n.target + ' ' + n.failureSummary?.split('\n').at(-1))
          issues.add(path + ' ' + issue.id + ' ' + nodes.join(' / '))
        }
      }
    }
    expect([...issues]).toEqual([])
  })
}

test('header and footer home links use the favicon logo', async ({ page }) => {
  await page.goto('/')
  const icon = page.locator('link[rel="icon"][type="image/svg+xml"]')
  await expect(icon).toHaveAttribute('href', '/icon.svg')
  for (const region of ['banner', 'contentinfo'] as const) {
    await page.goto('/#/math')
    const home = page.getByRole(region).getByRole('link', { name: 'QK++ ホーム' })
    const logo = home.locator('img')
    await expect(logo).toHaveAttribute('src', '/icon.svg')
    await expect(logo).toBeVisible()
    await logo.evaluate((img: HTMLImageElement) => img.decode())
    await home.press('Enter')
    await expect(page).toHaveURL(/#\/$/)
  }
})

test('the home tutorial link stays legible on hover', async ({ page }) => {
  requireFeatures('learn')
  await page.goto('/')
  const link = page.getByRole('main').getByRole('link', { name: '遊び方', exact: true })
  const color = await link.evaluate((el) => getComputedStyle(el).color)
  await link.hover()
  await expect(link).toHaveCSS('color', color)
  await expect(link).toHaveCSS('border-top-color', color)
})

test('the finder closes on a backdrop click but stays open on an inside click', async ({
  page,
}) => {
  await page.goto('/')
  await page.locator('main h1').first().waitFor()
  await page.keyboard.press('Control+k')
  const finder = page.getByRole('dialog', { name: '機能を探す' })
  await finder.getByRole('heading', { name: '機能を探す' }).click()
  await expect(finder).toBeVisible()
  await page.mouse.click(4, 4)
  await expect(finder).toBeHidden()
})
