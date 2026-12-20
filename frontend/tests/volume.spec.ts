import { test, expect, type Page } from '@playwright/test'
import { requireFeatures } from './features'

async function checkWidths(page: Page) {
  await page.evaluate(() => document.fonts.ready)
  for (const width of [360, 767, 768, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
      width,
    )
  }
}

test('large lists keep a bounded page and reset after filtering', async ({ page }) => {
  requireFeatures('events', 'clubs', 'learn', 'stats')
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({ textSize: 140, cardSize: 140, theme: 'dark' }),
    ),
  )
  const name = 'あいうえお'.repeat(4)
  const owner = { name, handle: 'member', id: 'member' }
  const rows = Array.from({ length: 365 }, (_, i) => ({
    id: 'item' + i,
    owner,
    teamSize: 1,
    venue: name,
    onsite: true,
    status: 'ended',
    name: name + i,
    title: name + i,
    author: name,
    collection: name,
    preset: 'standard',
    mode: 'league',
    start: Date.now(),
    entries: 50,
    rating: 1350,
    solves: 50,
    size: 50,
  }))
  const calls: string[] = []
  let signal = () => {}
  await page.routeWebSocket('**/api/ws', (client) => {
    const server = client.connectToServer()
    signal = () =>
      client.send(
        JSON.stringify({ changed: true, play: { lobby: false, table: false, notices: false } }),
      )
    client.onMessage((frame) => {
      if (typeof frame !== 'string') return server.send(frame)
      const { id, op, data } = JSON.parse(frame)
      calls.push(op)
      const send = (result: unknown) => client.send(JSON.stringify({ id, ok: true, data: result }))
      if (op === 'events.list' || op === 'clubs.list') return send(rows)
      if (op === 'learn.catalog') return send({ items: rows, rating: 1400 })
      if (op === 'stats.book') {
        const first = data.filter?.offset ?? 0
        const entries = Array.from({ length: 36 }, (_, i) => ({
          number: String(first + i + 2),
          count: 123456,
          kinds: ['play'],
          last: Date.now(),
        }))
        return send({
          entries,
          matched: 24001,
          owner,
          missing: [],
          total: 42,
          cards: [1],
          sizes: [1, 2, 3, 4, 5],
          played: [],
          found: 12345,
          discoveries: 12345,
        })
      }
      if (op === 'stats.detail') {
        const entry = { at: Date.now(), kind: 'play', cards: '2', number: '2' }
        return send({
          personal: Array(50).fill(entry),
          earliest: entry,
          total: 1460,
          site: [],
          recipes: ['2'],
        })
      }
      server.send(frame)
    })
  })
  await page.goto('/#/events')
  const next = page.getByRole('button', { name: '次へ', exact: true })
  await expect(page.locator('main .event')).toHaveCount(30)
  await next.press('Enter')
  await expect(page.locator('main h2').first()).toContainText(name + '30')
  await checkWidths(page)
  await page.getByLabel('大会を検索').fill('364')
  await expect(page.locator('main .event')).toHaveCount(1)
  await page.goto('/#/clubs')
  await next.press('Enter')
  await expect(page.locator('main h2').first()).toContainText(name + '30')
  await page.getByLabel('クラブ名で探す').fill('364')
  await expect(page.locator('main h2')).toContainText(name + '364')
  await page.goto('/#/learn/puzzles')
  await expect(page.locator('tbody tr')).toHaveCount(50)
  await next.press('Enter')
  await expect(page.locator('tbody tr').first()).toContainText(name + '50')
  await checkWidths(page)
  await page.goto('/#/stats/book')
  const entries = page.locator('button.item')
  await expect(entries).toHaveCount(36)
  await checkWidths(page)
  await next.press('Enter')
  await expect(entries.first().locator('strong')).toHaveText('38')
  await expect(entries).toHaveCount(36)
  await page.getByRole('button', { name: '前へ', exact: true }).press('Enter')
  await expect(entries.first().locator('strong')).toHaveText('2')
  await entries.first().press('Enter')
  const dialog = page.getByRole('dialog')
  const pager = dialog.getByRole('navigation', { name: '出会いの記録' })
  await expect(pager).toContainText('1〜50件 / 1460件')
  await pager.getByRole('button', { name: '次へ' }).press('Enter')
  await expect(pager).toContainText('51〜100件 / 1460件')
  await expect(dialog).toContainText('最初の出会い')
  await checkWidths(page)
  await page.waitForTimeout(250)
  calls.length = 0
  for (let i = 0; i < 50; i++) signal()
  await page.waitForTimeout(300)
  expect(calls).toEqual([])
  expect(errors).toEqual([])
})
