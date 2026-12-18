import { test, expect, type Page } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import { withPreview } from '../scripts/test-server.mjs'

// Each account scenario gets its own store and per-IP authentication limit.
// Keep using the supplied instance for test:e2e.
if (process.env.QK_ISOLATE_ACCOUNTS === '1') {
  test.use({ baseURL: async ({}, use) => withPreview(use) })
}

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const link = (page: Page, name: string) =>
  page.locator('main').getByRole('link', { name, exact: true })
async function register(page: Page) {
  const handle = 'test' + randomUUID().replaceAll('-', '').slice(0, 10)
  const email = handle + '@example.invalid'
  const password = randomUUID()
  await page.goto('/#/user/register')
  await page.getByLabel('表示名', { exact: true }).fill(handle)
  await page.getByLabel('ユーザーID', { exact: true }).fill(handle)
  await page.getByLabel('メールアドレス', { exact: true }).fill(email)
  await page.getByLabel('パスワード', { exact: true }).fill(password)
  await button(page, '登録する').click()
  await expect(page).toHaveURL(/#\/user$/)
  await expect(page.locator('header')).toContainText(handle)
  return { email, password, handle }
}
async function login(page: Page, user: Awaited<ReturnType<typeof register>>) {
  await page.goto('/#/user/login')
  await page.getByLabel('メールアドレス', { exact: true }).fill(user.email)
  await page.getByLabel('パスワード', { exact: true }).fill(user.password)
  await button(page, 'ログイン').click()
  await expect(page.locator('header')).toContainText(user.handle)
}
async function fits(page: Page) {
  await page.evaluate(() => document.fonts.ready)
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
    page.viewportSize()!.width,
  )
}

test('a new guest joins a waiting host in one click from the home screen', async ({
  page,
  browser,
}) => {
  const other = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    const { handle } = await register(page)
    await page.goto('/')
    await button(page, '部屋を作る').click()
    await button(page, '設定を変更').waitFor()
    await other.goto('/')
    const row = other.locator('main .room').filter({ hasText: handle })
    await row.getByRole('button', { name: '参加', exact: true }).click()
    await expect(other).toHaveURL(page.url())
    await expect(button(other, '準備完了')).toBeVisible()
    await button(other, '退室').click()
    await button(page, '退室').click()
  } finally {
    await other.close()
  }
})

test('numbers entered on home go to the book without HNP and survive registration', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/')
  await page.getByLabel('数字または札', { exact: true }).fill('QK')
  await button(page, '判定').click()
  await expect(page.getByText('No.198', { exact: true })).toBeVisible()
  await register(page)
  await page.goto('/#/stats')
  await expect(page.locator('main')).toContainText('1213')
  await fits(page)
  await page.locator('button.item').filter({ hasText: '1213' }).first().click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('調べた')
  await expect(dialog).not.toContainText('HNP')
  await expect(dialog).toContainText('4通り')
  await page.keyboard.press('Escape')
  await link(page, '夜空ビュー').click()
  await expect(page.locator('canvas')).toBeVisible()
  await button(page, '図鑑で見る').click()
  await expect(dialog.getByRole('heading', { name: '47', exact: true })).toBeVisible()
  await page.keyboard.press('Escape')
  await fits(page)
})

test('account settings sync, privacy works, follows become friends and clubs can be joined', async ({
  page,
  browser,
}) => {
  const other = await browser.newPage({ viewport: { width: 360, height: 780 } })
  const device = await browser.newPage()
  try {
    const a = await register(page),
      b = await register(other)
    await page.goto('/#/settings')
    await button(page, '表示').click()
    await page.getByRole('combobox', { name: 'テーマ', exact: true }).selectOption('dark')
    await button(page, '設定を保存').click()
    await expect(page.getByText('設定を保存しました。')).toBeVisible()
    await login(device, a)
    await expect(device.locator('html')).toHaveAttribute('data-theme', 'dark')
    await device.goto('/#/settings')
    await button(device, '表示').click()
    await device.getByRole('combobox', { name: '札の表記', exact: true }).selectOption('numbers')
    await page.getByRole('combobox', { name: 'テーマ', exact: true }).selectOption('light')
    await button(page, '設定を保存').click()
    await expect(device.locator('html')).toHaveAttribute('data-theme', 'light')
    await expect(device.getByRole('combobox', { name: '札の表記', exact: true })).toHaveValue(
      'numbers',
    )
    await button(device, '設定を保存').click()
    await expect(page.getByRole('combobox', { name: '札の表記', exact: true })).toHaveValue(
      'numbers',
    )
    await page.goto('/#/user/privacy')
    await page.getByRole('combobox', { name: 'プロフィール', exact: true }).selectOption('friends')
    await button(page, '保存').click()
    await expect(page).toHaveURL(/#\/user$/)
    await other.goto('/#/user/' + a.handle)
    await expect(other.getByText('プロフィールは非公開です。')).toBeVisible()
    await button(other, 'フォロー').click()
    await page.goto('/#/user/' + b.handle)
    await button(page, 'フォロー').click()
    await expect(button(other, '通信対局')).toBeVisible()
    await expect(other.getByRole('heading', { name: 'レーティング' })).toBeVisible()
    await fits(other)
    await page.goto('/#/clubs')
    await button(page, 'クラブを作る').click()
    await page.getByLabel('クラブ名', { exact: true }).fill('同好会' + a.handle)
    await button(page, '作成').click()
    await expect(page).toHaveURL(/#\/clubs\/[a-f0-9]+/)
    await other.goto(page.url())
    await button(other, '参加').click()
    await expect(page.locator('tbody')).toContainText(b.handle)
    await fits(other)
  } finally {
    await other.close()
    await device.close()
  }
})

test('rated spectators see live clocks, read-only chat and optional hands', async ({
  page,
  browser,
}) => {
  const watch = await browser.newPage({ viewport: { width: 360, height: 820 } })
  try {
    await register(page)
    await page.goto('/#/play')
    await button(page, '部屋を作る').click()
    await button(page, '設定を変更').click()
    const config = page.getByRole('dialog')
    await config.getByLabel('先手').selectOption({ index: 1 })
    await config.getByLabel('時計').selectOption('fischer')
    await config.getByLabel('レート戦').check()
    const reveal = config.getByLabel('観戦者に手札を公開')
    await expect(reveal).not.toBeChecked()
    await reveal.press('Space')
    await expect(config.getByLabel('レート戦')).toBeChecked()
    await button(page, '設定を保存').click()
    await button(page, 'botを追加').click()
    await watch.addInitScript(() => {
      localStorage.setItem(
        'qk.prefs',
        JSON.stringify({ textSize: 140, cardSize: 140, theme: 'dark' }),
      )
    })
    await watch.goto(page.url().replace('/room/', '/watch/'))
    await expect(watch.getByText('観戦者に手札を公開', { exact: true })).toBeVisible()
    const chat = watch.getByRole('log', { name: 'チャットの履歴' })
    await expect(chat).toBeVisible()
    await expect(watch.getByLabel('メッセージ', { exact: true })).toHaveCount(0)
    await button(page, '対局開始').click()
    await expect(watch.getByRole('timer')).toBeVisible()
    const hands = watch.getByRole('group', { name: /の公開手札/ })
    await expect(hands).toHaveCount(2)
    await expect(page.getByRole('group', { name: /の公開手札/ })).toHaveCount(0)
    await expect(page.getByText('観戦者にもメッセージが表示されます。')).toBeVisible()
    await page.getByLabel('メッセージ', { exact: true }).fill('よろしくお願いします')
    await button(page, '送信').click()
    await expect(chat).toContainText('よろしくお願いします')
    await expect(watch.getByText('スタンプ', { exact: true })).toHaveCount(0)
    await expect(button(watch, '送信')).toHaveCount(0)
    await button(page, '1枚引く').click()
    await expect(watch.getByRole('log', { name: '対局中の数譜' })).toContainText('D(?)')
    await expect(hands.first().locator('.card')).toHaveCount(12)
    for (const width of [360, 767, 768, 1280]) {
      await watch.setViewportSize({ width, height: 820 })
      await fits(watch)
      expect(
        await hands.evaluateAll((rows) => rows.every((r) => r.scrollWidth <= r.clientWidth)),
      ).toBe(true)
    }
    const overlay = page.url().replace('/room/', '/overlay/')
    await watch.goto(overlay)
    await expect(watch.getByRole('timer')).toBeVisible()
    await expect(chat).toContainText('よろしくお願いします')
    await expect(hands).toHaveCount(2)
    await expect(hands.first().locator('.card').last()).toBeInViewport()
    for (const flag of ['n', 'h']) {
      await watch.goto(overlay + '/~' + flag)
      await expect(watch.getByRole('timer')).toBeVisible()
      await expect(chat).toHaveCount(0)
      await expect(hands).toHaveCount(flag === 'h' ? 0 : 2)
    }
    page.once('dialog', (d) => d.accept())
    await button(page, '投了する').click()
  } finally {
    await watch.close()
  }
})

test('online tournament publishes the organizer’s hand setting and live chat', async ({
  page,
  browser,
}) => {
  const other = await browser.newPage()
  const watch = await browser.newPage()
  try {
    await Promise.all([register(page), register(other)])
    await page.goto('/#/events/new')
    await page.getByLabel('大会名').fill('観戦テスト')
    await page.getByLabel('全卓で観戦者に手札を公開').check()
    await button(page, '大会を公開').click()
    await expect(page).toHaveURL(/#\/events\/[a-f0-9]+$/)
    await other.goto(page.url())
    for (const p of [page, other]) {
      await expect(p.getByText('観戦者に手札を公開')).toBeVisible()
      await button(p, '参加登録').click()
      await button(p, 'チェックイン').click()
    }
    page.on('dialog', (d) => d.accept())
    await button(page, '大会開始').click()
    await link(page, '卓に入る').waitFor()
    await watch.goto(page.url())
    await link(watch, '観戦').click()
    for (const p of [page, other]) {
      await link(p, '卓に入る').click()
      await button(p, '準備完了').click()
    }
    await expect(watch.getByRole('timer')).toBeVisible()
    await expect(watch.getByRole('group', { name: /の公開手札/ })).toHaveCount(2)
    await page.getByLabel('メッセージ', { exact: true }).fill('大会の対局です')
    await button(page, '送信').click()
    await expect(watch.getByRole('log', { name: 'チャットの履歴' })).toContainText('大会の対局です')
    await button(page, '投了する').click()
  } finally {
    await other.close()
    await watch.close()
  }
})

test('in-person event runs from enrollment to a PDF award', async ({ page, browser }) => {
  const other = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    const host = await register(page)
    await register(other)
    await page.goto('/#/events/new')
    await page.getByLabel('大会名').fill('卓上大会' + host.handle)
    await page.getByRole('combobox', { name: '会場', exact: true }).selectOption({ label: '対面' })
    await page.getByLabel('会場名').fill('第1会場')
    await button(page, '大会を公開').click()
    await expect(page).toHaveURL(/#\/events\/[a-f0-9]+$/)
    await other.goto(page.url())
    for (const p of [page, other]) {
      await button(p, '参加登録').click()
      await button(p, 'チェックイン').click()
    }
    page.on('dialog', (d) => d.accept())
    await button(page, '大会開始').click()
    await expect(link(other, '審判・記録')).toBeVisible()
    await fits(other)
    await page.getByText('結果入力', { exact: true }).click()
    await page
      .getByRole('combobox', { name: '勝者', exact: true })
      .selectOption({ label: host.handle })
    await button(page, '結果を確定').click()
    await expect(other.getByRole('heading', { name: '最終順位' })).toBeVisible()
    await expect(other.locator('tbody tr').first()).toContainText(host.handle)
    await fits(other)
    const pending = page.waitForEvent('download')
    await button(page, 'PDF').first().click()
    const download = await pending
    const bytes = []
    for await (const chunk of await download.createReadStream()) bytes.push(chunk)
    expect(Buffer.concat(bytes).toString('latin1')).toMatch(/^%PDF-1.4[\s\S]*%%EOF\n$/)
  } finally {
    await other.close()
  }
})

// Prepare multiple completed matches using exactly the same public API as
// the table. Never inject state directly into the client or database.
async function operation(page: Page, op: string, data: object = {}) {
  return page.evaluate(
    ({ op, data }) =>
      new Promise<any>((resolve, reject) => {
        const url = new URL('/api/ws', location.href)
        url.protocol = location.protocol === 'https:' ? 'wss:' : 'ws:'
        const socket = new WebSocket(url)
        socket.onopen = () => socket.send(JSON.stringify({ id: 1, op, data }))
        socket.onmessage = ({ data }) => {
          const response = JSON.parse(data)
          if (response.id !== 1) return
          socket.close()
          if (response.ok) resolve(response.data)
          else reject(new Error(op + ' ' + response.error))
        }
        socket.onclose = () => reject(new Error('Disconnected during ' + op))
      }),
    { op, data },
  )
}

test('ranked history keeps a progression, rank, and links after five games', async ({
  page,
  browser,
}) => {
  const second = await browser.newPage()
  try {
    await page.setViewportSize({ width: 360, height: 800 })
    const first = await register(page)
    await register(second)
    const rooms: string[] = []
    for (let i = 0; i < 5; i++) {
      const { id } = await operation(page, 'play.create')
      rooms.push(id)
      const { config } = await operation(page, 'play.room', { id })
      config.ranked = true
      config.first = 0
      await operation(page, 'play.config', { id, config })
      await operation(second, 'play.join', { id })
      const { setupRevision } = await operation(second, 'play.room', { id })
      await operation(second, 'play.ready', { id, ready: true, setupRevision })
      await operation(page, 'play.start', { id })
      await operation(i % 2 ? page : second, 'play.leave', { id })
    }
    const profile = await operation(page, 'stats.profile')
    expect(profile.ratedGames).toEqual(5)
    expect(profile.rank).toBe('初段')
    expect((await operation(second, 'stats.profile')).rank).toBe('1級')
    await page.goto('/#/history')
    await page.getByRole('checkbox', { name: 'レート戦' }).check()
    const trend = page.getByRole('region', { name: 'レートの推移' })
    await expect(trend).toContainText('通算5局')
    await expect(trend).toContainText('第5局')
    await trend.getByRole('slider').press('ArrowLeft')
    await expect(trend).toContainText('第4局')
    await expect(trend.getByRole('link')).toHaveAttribute('href', '#/replay/' + rooms[3])
    await fits(page)
    await page.goto('/#/user/' + first.handle)
    await expect(trend).toContainText('通算5局')
    await expect(page.getByText('初段', { exact: true })).toBeVisible()
    await fits(page)
    await link(page, '段級位の免状').click()
    await expect(page.getByRole('heading', { name: profile.rank, exact: true })).toBeVisible()
    await expect(page.getByRole('row', { name: /1499以下/ })).toContainText('1級から')
    await expect(page.getByRole('row', { name: /1500以上/ })).toContainText('初段から')
    await fits(page)
    const download = page.waitForEvent('download')
    await button(page, '免状をPDFで保存').click()
    expect((await download).suggestedFilename()).toMatch(/\.pdf$/)
  } finally {
    await second.close()
  }
})

test('three- and four-player games share one rating, trend and leaderboard', async ({
  page,
  browser,
}) => {
  const opponents = await Promise.all([browser.newPage(), browser.newPage(), browser.newPage()])
  try {
    const { handle } = await register(page)
    await Promise.all(opponents.map(register))
    for (const size of [2, 3, 4]) {
      const seats = opponents.slice(0, size - 1)
      const room = await operation(page, 'play.create')
      await operation(page, 'play.config', { ...room, config: { ranked: true, first: 0 } })
      for (const p of seats) await operation(p, 'play.join', room)
      for (const p of seats) await operation(p, 'play.ready', { ...room, ready: true })
      await operation(page, 'play.start', room)
      for (const p of seats) await operation(p, 'play.leave', room)
    }
    const { ratings } = await operation(page, 'stats.profile')
    const value = String(Math.round(ratings['standard:3'].rating))
    await page.setViewportSize({ width: 360, height: 800 })
    await page.goto('/#/user/' + handle)
    const row = page.getByRole('row').filter({ hasText: '3人以上' })
    await expect(row.getByRole('cell')).toHaveText(['素数大富豪', '3人以上', value, '2'])
    const trend = page.getByRole('region', { name: 'レートの推移' })
    const group = page.getByLabel('レート区分')
    await expect(group.locator('option')).toHaveText([
      '素数大富豪 ・ 3人以上',
      '素数大富豪 ・ 2人戦',
    ])
    await expect(trend).toContainText('通算2局')
    await group.selectOption('standard:2')
    await expect(trend).toContainText('通算1局')
    await fits(page)
    await page.goto('/#/stats/leaders')
    await expect(group.locator('option')).toHaveText(['2人戦', '3人以上'])
    const entry = page.getByRole('row').filter({ hasText: handle })
    await expect(entry).toContainText(String(Math.round(ratings['standard:2'].rating)))
    await group.press('ArrowDown')
    await expect(entry).toContainText(value)
    await fits(page)
  } finally {
    await Promise.all(opponents.map((p) => p.close()))
  }
})

test('verified and self-reported scores can supplement frequencies without granting HNP', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 800 })
  const account = await register(page)
  const text = 'east:QK\nwest:6=2*3'
  const { id } = await operation(page, 'math.record', { text, members: { east: account.handle } })
  await operation(page, 'math.decide', { id, approve: true })
  await operation(page, 'math.import', { text, name: 'west' })
  await page.goto('/#/stats/numbers')
  await page.getByRole('checkbox', { name: '承認済みの対面記録' }).check()
  await page.getByRole('checkbox', { name: '自己申告の数譜' }).check()
  await expect(button(page, '1213')).toBeVisible()
  await expect(button(page, '6')).toBeVisible()
  await expect(page.locator('main')).toContainText('0局')
  await fits(page)
  await page.getByRole('combobox', { name: '対局の種類' }).selectOption('rated')
  await expect(button(page, '1213')).not.toBeVisible()
  const profile = await operation(page, 'stats.profile')
  expect(profile.count).toBe(0)
  expect(profile.discoveries).toBe(0)
})

test('withdrawing book access removes the previous encounter from an open dialog', async ({
  page,
  browser,
}) => {
  const visitor = await browser.newPage()
  try {
    const owner = await register(page)
    const { id } = await operation(page, 'math.record', {
      text: 'east:QK\nwest:6=2*3',
      members: { east: owner.handle },
    })
    await operation(page, 'math.decide', { id, approve: true })
    await visitor.goto('/#/stats/book/' + owner.handle)
    await visitor.locator('button.item').filter({ hasText: '1213' }).click()
    const dialog = visitor.getByRole('dialog')
    await expect(dialog).toContainText('最初の出会い')
    await page.goto('/#/user/privacy')
    await page.getByRole('combobox', { name: '図鑑', exact: true }).selectOption('private')
    await button(page, '保存').click()
    await expect(dialog).toContainText('非公開です')
    await expect(dialog).not.toContainText('最初の出会い')
    await expect(dialog).not.toContainText('対面')
    await visitor.keyboard.press('Escape')
    await expect(visitor.locator('main')).toContainText('非公開です')
    await expect(visitor.locator('button.item')).toHaveCount(0)
  } finally {
    await visitor.close()
  }
})

test('credential changes invalidate open devices and withdrawal requires separate confirmation', async ({
  page,
  browser,
}) => {
  const device = await browser.newPage()
  try {
    const original = await register(page)
    await login(device, original)
    await operation(page, 'math.mark', { kind: 'lookup', number: '1213' })
    await device.goto('/#/stats')
    await device.locator('button.item').filter({ hasText: '1213' }).click()
    await expect(device.getByRole('dialog')).toContainText('最初の出会い')
    const changed = { ...original, email: 'next' + original.email, password: randomUUID() }
    await page.goto('/#/user/settings')
    await page.getByLabel('メールアドレス', { exact: true }).fill(changed.email)
    await page.getByLabel('現在のパスワード', { exact: true }).fill(original.password)
    await page.getByLabel('新しいパスワード', { exact: true }).fill(changed.password)
    await button(page, '変更を保存').click()
    await expect(page).toHaveURL(/#\/user$/)
    await expect(device.locator('header')).toContainText('ログイン')
    await expect(device.getByRole('dialog')).toHaveCount(0)
    await expect(device.locator('button.item')).toHaveCount(0)
    await login(device, changed)
    await page.goto('/#/user/settings')
    await expect(page.getByLabel('メールアドレス', { exact: true })).toHaveValue(changed.email)
    await page.getByLabel('現在のパスワード', { exact: true }).fill(changed.password)
    await page.getByText('退会する', { exact: true }).click()
    await page.getByRole('checkbox', { name: '退会してアカウントを削除します' }).check()
    await expect(button(page, '退会を確定')).toBeDisabled()
    await page.getByLabel('パスワードの確認', { exact: true }).fill(changed.password)
    await button(page, '退会を確定').click()
    await expect(page.locator('header')).toContainText('ログイン')
    await expect(device.locator('header')).toContainText('ログイン')
    await expect(device.locator('main')).not.toContainText(original.handle)
  } finally {
    await device.close()
  }
})

test('a custom AA deck against a bot stays self-reported after guest registration', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 760 })
  await page.goto('/#/stats')
  await link(page, '2枚素数表').click()
  const chart = page.getByRole('table', { name: '先頭と末尾の札で引く2枚素数' })
  await expect(chart.getByRole('button')).toHaveCount(39)
  await expect(chart.getByText('113', { exact: true })).toHaveCount(2)
  const room = await operation(page, 'play.create')
  const { config } = await operation(page, 'play.room', room)
  config.first = 0
  config.settings.handSize = 2
  config.settings.deck = '4*A'
  config.settings.jokers = 0
  await operation(page, 'play.config', { ...room, config })
  await operation(page, 'play.bot', { ...room, level: 1 })
  await operation(page, 'play.start', room)
  const { eventView } = await operation(page, 'play.room', room)
  await operation(page, 'play.action', {
    ...room,
    index: 0,
    action: { type: 'play', cards: eventView.hands[0].map((c: { card: string }) => c.card) },
  })
  const guest = await operation(page, 'stats.book')
  expect(guest.entries[0]).toMatchObject({ number: '11', hnp: false })
  expect(guest.missing).toContain('11')
  await register(page)
  const registered = await operation(page, 'stats.book')
  expect(registered.entries[0]).toMatchObject({ number: '11', hnp: false })
  expect(registered.missing).toContain('11')
  const practice = await operation(page, 'play.practice', {
    position: { hands: [['A', 'K'], ['3']], deck: [], turn: 0, settings: {}, revolution: false },
    level: 1,
    seat: 0,
  })
  await operation(page, 'play.action', {
    ...practice,
    index: 0,
    action: { type: 'play', cards: ['A', 'K'] },
  })
  await page.goto('/#/stats/pairs')
  await expect(chart.getByRole('button', { name: 'AとAで11 未達成' })).toBeVisible()
  await expect(chart.getByRole('button', { name: 'AとKで113 未達成' })).toBeVisible()
  await expect(page.getByRole('progressbar', { name: '数の種類' })).toHaveAttribute('max', '38')
  await expect(page.getByRole('progressbar', { name: '数の種類' })).toHaveAttribute('value', '0')
  await expect(page.getByRole('progressbar', { name: '札の並び' })).toHaveAttribute('value', '0')
  await page.getByRole('combobox', { name: '使う札で絞り込み' }).selectOption('Q')
  await expect(button(page, 'Q・K')).toBeVisible()
  await expect(button(page, 'J・3')).not.toBeVisible()
  await chart.getByRole('button', { name: 'AとAで11 未達成' }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await expect(page.getByRole('dialog')).not.toContainText('HNP')
  await page.keyboard.press('Escape')
  await fits(page)
})

test('turn alerts follow a player outside the table and expire on the next turn', async ({
  page,
  browser,
}) => {
  const peer = await browser.newPage()
  try {
    const host = await register(page)
    await register(peer)
    await page.setViewportSize({ width: 360, height: 780 })
    await page.goto('/#/notices')
    await peer.goto('/#/user/' + host.handle)
    await button(peer, 'フォロー').click()
    await expect(page.locator('main')).toContainText('フォローされました')
    const room = await operation(page, 'play.create')
    await operation(page, 'play.config', { ...room, config: { title: '練習卓', first: 0 } })
    await operation(peer, 'play.join', room)
    await operation(peer, 'play.ready', { ...room, ready: true })
    await operation(page, 'play.start', room)
    const turn = page.locator('main .entry').filter({ hasText: '練習卓であなたの手番です。' })
    await expect(turn).toBeVisible()
    await expect(page.getByRole('status')).toContainText('あなたの手番')
    await page.getByLabel('通知の種類').selectOption('turn')
    await button(page, '通常の手番を既読にする').click()
    await expect(button(page, '未読に戻す')).toBeVisible()
    await button(page, '未読に戻す').click()
    await expect(turn).toContainText('未読')
    await fits(page)
    await operation(page, 'play.action', { ...room, index: 0, action: { type: 'pass' } })
    await expect(turn).toHaveCount(0)
    await page.getByLabel('通知の種類').selectOption('')
    await expect(page.locator('main .entry')).toContainText('フォローされました')
    await expect(page.locator('main .entry')).toContainText('未読')
    await operation(page, 'play.leave', room)
    await link(page, '通知の設定').click()
    await expect(page.getByText('新しい通知を画面に表示する')).toBeVisible()
  } finally {
    await peer.close()
  }
})

test('club managers can review applications without showing applicants in the public roster', async ({
  page,
  browser,
}) => {
  const applicant = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    const owner = await register(page)
    const user = await register(applicant)
    await page.goto('/#/clubs')
    await button(page, 'クラブを作る').click()
    await page.getByLabel('クラブ名', { exact: true }).fill(owner.handle + '研究会')
    await page.getByRole('combobox', { name: '参加方法', exact: true }).selectOption('request')
    await button(page, '作成').click()
    await expect(page).toHaveURL(/#\/clubs\/[a-f0-9]+/)
    await applicant.goto(page.url())
    await button(applicant, '参加を申請').click()
    const requests = page.getByRole('region', { name: '参加申請' })
    await expect(requests).toContainText(user.handle)
    await expect(applicant.locator('tbody')).not.toContainText(user.handle)
    await expect(button(applicant, '部屋を作る')).not.toBeVisible()
    await fits(applicant)
    await button(applicant, '申請を取り消す').click()
    await expect(requests).not.toBeVisible()
    await button(applicant, '参加を申請').click()
    await button(page, '見送る').click()
    await expect(button(applicant, '参加を申請')).toBeVisible()
    await button(applicant, '参加を申請').click()
    await button(page, '承認').click()
    await expect(applicant.locator('tbody')).toContainText(user.handle)
    await button(page, '編集').click()
    await page.getByRole('combobox', { name: '参加方法', exact: true }).selectOption('closed')
    await button(page, '保存').click()
    await expect(applicant.locator('main')).toContainText('募集停止')
    await expect(button(applicant, '部屋を作る')).toBeVisible()
    applicant.once('dialog', (dialog) => dialog.accept())
    await button(applicant, '脱退').click()
    await expect(applicant).toHaveURL(/#\/clubs$/)
    await applicant.goto(page.url())
    await expect(applicant.locator('main')).toContainText('募集停止')
    await expect(button(applicant, '参加')).not.toBeVisible()
    await expect(button(applicant, '参加を申請')).not.toBeVisible()
    await fits(applicant)
  } finally {
    await applicant.close()
  }
})

test('edits while a preference save is pending survive acknowledgement', async ({ page }) => {
  let forward: (() => void) | undefined
  let hold = true
  await page.routeWebSocket('**/api/ws', (route) => {
    const server = route.connectToServer()
    route.onMessage((frame) => {
      if (hold && typeof frame === 'string' && JSON.parse(frame).op === 'prefs.save') {
        hold = false
        forward = () => server.send(frame)
      } else server.send(frame)
    })
  })
  await register(page)
  await page.goto('/#/settings')
  await button(page, '表示').click()
  await page.getByRole('combobox', { name: 'テーマ', exact: true }).selectOption('dark')
  await button(page, '設定を保存').click()
  await expect.poll(() => !!forward).toBe(true)
  const notation = page.getByRole('combobox', { name: '札の表記', exact: true })
  await notation.selectOption('numbers')
  forward!()
  await expect(
    page.getByText('送信した設定を保存しました。その後の変更は未保存です。'),
  ).toBeVisible()
  await expect(notation).toHaveValue('numbers')
  await expect(button(page, '設定を保存')).toBeEnabled()
  await button(page, '設定を保存').click()
  await expect(page.getByText('設定を保存しました。')).toBeVisible()
  await page.reload()
  await button(page, '表示').click()
  await expect(notation).toHaveValue('numbers')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
})
