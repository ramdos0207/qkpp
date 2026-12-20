import { expect, test, type Page } from '@playwright/test'
import { parseFeatures } from '../src/features'
import { flags } from './features'

const sections = Object.keys(flags) as (keyof typeof flags)[]
const disabled = sections.filter((key) => !flags[key])

test('feature names are opt-in and matched individually', () => {
  expect(parseFeatures()).toEqual({ learn: false, stats: false, clubs: false, events: false })
  expect(parseFeatures('events, learn,clubs-disabled,statistics')).toEqual({
    learn: true,
    stats: false,
    clubs: false,
    events: true,
  })
})

const removedLessons = ['drill', 'families', 'arrange', 'recall', 'review', 'revisit', 'plan']

async function checkLinks(page: Page) {
  await expect(
    page.locator(removedLessons.map((name) => `a[href^="#/learn/${name}"]`).join(',')),
  ).toHaveCount(0)
  await expect(page.locator('a[href="#/stats/goals"]')).toHaveCount(0)
  for (const key of disabled) {
    await expect(page.locator(`a[href="#/${key}"], a[href^="#/${key}/"]`)).toHaveCount(0)
  }
}

test('navigation, stored shortcuts, finder and app shortcuts follow the build', async ({
  page,
  request,
}) => {
  const operations = new Set<string>()
  page.on('websocket', (ws) => {
    if (ws.url().endsWith('/api/ws')) {
      ws.on('framesent', ({ payload }) => operations.add(JSON.parse(payload.toString()).op))
    }
  })
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({
        homeLinks: 'stats/goals,stats/sky,learn/plan,learn/solo,clubs,events,history',
        theme: 'dark',
        textSize: 140,
        cardSize: 140,
      }),
    ),
  )
  await page.goto('/')
  await expect(page.getByText(/^\d+室$/)).toBeVisible()
  await expect.poll(() => operations.has('play.lobby')).toBe(true)
  expect(operations.has('stats.profile')).toBe(flags.stats)
  expect(operations.has('learn.catalog')).toBe(flags.learn)
  const shortcuts = page.getByRole('navigation', { name: 'よく使う機能' })
  await expect(shortcuts.locator('[href="#/history"]')).toBeVisible()
  for (const key of sections) {
    await expect(shortcuts.locator(`[href^="#/${key}"]`)).toHaveCount(Number(flags[key]))
  }
  const app = await (await request.get('/manifest.webmanifest')).json()
  expect(app.shortcuts.some((item: { url: string }) => item.url === '/#/learn')).toBe(flags.learn)
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    if (width < 768) await page.getByRole('button', { name: 'メニューを開く' }).click()
    await checkLinks(page)
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
    await page.keyboard.press('Escape')
  }
  await page.keyboard.press('Control+k')
  const finder = page.getByRole('dialog', { name: '機能を探す' })
  await expect(finder).toBeVisible()
  await checkLinks(page)
  await finder.getByRole('searchbox').fill('467')
  await expect(finder.locator('[href="#/math/hand/467"]')).toBeVisible()
  await checkLinks(page)
  await finder.locator('[href="#/math/hand/467"]').press('Enter')
  await expect(page.getByRole('heading', { name: /出せる数/ })).toBeVisible()
  await page.getByRole('button', { name: '67を出した後の手札', exact: true }).click()
  await expect(page.getByRole('button', { name: '残りで探す' })).toBeVisible()
  await checkLinks(page)
})

test('removed learning pages and their deep links are unavailable', async ({ page }) => {
  for (const name of [
    ...removedLessons,
    'review/cut/record',
    'drill/personal',
    'plan/467',
    'recall/mix/review',
  ]) {
    await page.goto('/#/learn/' + name)
    await expect(page.getByRole('heading', { name: 'ページが見つかりません' })).toBeVisible()
  }
})

test('disabled deep links cannot load a feature, including event scorekeeping', async ({
  page,
}) => {
  const paths = {
    stats: ['stats', 'stats/sky', 'stats/triples', 'stats/quads', 'guide/book'],
    learn: ['learn', 'learn/editor', 'learn/puzzles/cut', '%6cearn/tutorial'],
    events: ['events', 'events/new', 'math/live/example/table'],
    clubs: ['clubs', 'clubs/example'],
  }
  for (const path of disabled.flatMap((key) => paths[key])) {
    await page.goto('/#/' + path)
    await expect(page.getByRole('heading', { name: 'ページが見つかりません' })).toBeVisible()
    await checkLinks(page)
  }
  await page.goto('/#/math/live')
  await expect(page.getByRole('button', { name: '対局を始める' })).toBeVisible()
})

test('cross-links from guides, settings, profiles and other features respect the build', async ({
  page,
}) => {
  for (const path of [
    'play',
    'user',
    'notices',
    'guide',
    'guide/study',
    'guide/review',
    'settings/home',
    'settings/notices',
    ...(flags.stats
      ? ['stats/book', 'stats/pairs', 'stats/triples', 'stats/quads', 'guide/book']
      : []),
    ...(flags.learn ? ['learn', 'learn/solo', 'learn/puzzles', 'learn/tutorial'] : []),
    ...(flags.events ? ['events'] : []),
  ]) {
    await page.goto('/#/' + path)
    await expect(page.locator('main h1').first()).toBeAttached()
    await expect(page.locator('main')).not.toContainText('ページが見つかりません')
    if (path === 'settings/home') {
      await page.getByText('機能を追加する', { exact: true }).click()
      await expect(page.getByText('組み切りの練習')).toHaveCount(0)
    }
    if (path === 'settings/notices') {
      await expect(page.getByText('大会の開始・呼び出し')).toHaveCount(Number(flags.events))
      await expect(page.getByText('クラブの参加申請・承認')).toHaveCount(Number(flags.clubs))
    }
    if (path === 'stats/pairs') {
      await expect(page.getByRole('heading', { name: '自分の2枚以下の素数' })).toBeVisible()
      await expect(page.getByText(/この範囲で練習/)).toHaveCount(0)
    }
    await checkLinks(page)
  }
})

test('review keeps play available and only offers the editor with learning', async ({ page }) => {
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await page.goto('/#/play')
  await button('部屋を作る').click()
  await button('設定を変更').click()
  const settings = page.getByRole('dialog')
  await expect(settings.locator('option[value="club"]')).toHaveCount(Number(flags.clubs))
  await settings.getByLabel('先手').selectOption({ index: 1 })
  await button('設定を保存').click()
  await button('botを追加').click()
  await button('対局開始').click()
  await expect(button('パス')).toBeEnabled()
  page.once('dialog', (dialog) => dialog.accept())
  await button('投了する').click()
  await page.getByRole('link', { name: '局後検討' }).click()
  await expect(button('そのまま指す')).toBeEnabled()
  await expect(button('局面エディタで調整する')).toHaveCount(Number(flags.learn))
  await checkLinks(page)
})

test('the inbox and unread count exclude notices for disabled features', async ({ page }) => {
  const entries = [
    { kind: 'follow', path: '/user/example', message: 'フォローのお知らせ', visible: true },
    { kind: 'event', path: '/room/example', message: '大会の呼び出し', visible: flags.events },
    { kind: 'club', path: '/clubs/example', message: 'クラブの承認', visible: flags.clubs },
    { kind: 'other', path: '/learn/plan/467', message: '練習のお知らせ', visible: false },
    { kind: 'other', path: '/learn/puzzles/cut', message: '詰めのお知らせ', visible: flags.learn },
    { kind: 'other', path: '/stats/sky', message: '統計のお知らせ', visible: flags.stats },
  ]
  const notices = entries.map(({ kind, path, message }, id) => ({
    id: String(id),
    kind,
    path,
    message,
    read: false,
    at: Date.now(),
  }))
  const user = {
    id: 'viewer',
    name: '閲覧者',
    guest: true,
    clubs: [],
    friends: [],
    unread: notices.length,
  }
  await page.route('**/api/session', (route) => route.fulfill({ json: { ok: true, data: user } }))
  await page.routeWebSocket('**/api/ws', (socket) => {
    socket.onMessage((frame) => {
      const { op, id } = JSON.parse(frame.toString())
      const data = op === 'notices.list' ? notices : user
      socket.send(JSON.stringify({ id, ok: true, data }))
    })
  })
  await page.goto('/#/notices')
  const count = entries.filter((entry) => entry.visible).length
  await expect(page.locator('main .entry')).toHaveCount(count)
  await expect(page.getByRole('link', { name: '通知 未読' + count + '件' })).toBeVisible()
  for (const entry of entries) {
    await expect(page.getByText(entry.message, { exact: true })).toHaveCount(Number(entry.visible))
  }
})
