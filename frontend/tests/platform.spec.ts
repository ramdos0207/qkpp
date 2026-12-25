import { test, expect, type Page } from './fixtures'
import { randomUUID } from 'node:crypto'
import { readFile } from 'node:fs/promises'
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
  await button(page, 'メールアドレスでログイン').click()
  await page.getByLabel('メールアドレス', { exact: true }).fill(user.email)
  await page.getByLabel('パスワード', { exact: true }).fill(user.password)
  await button(page, 'ログイン').click()
  await expect(page).toHaveURL(/#\/$/)
  await expect(button(page, '部屋を作る')).toBeVisible()
  await expect(page.locator('header')).toContainText(user.handle)
}
async function fits(page: Page) {
  await page.evaluate(() => document.fonts.ready)
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
    page.viewportSize()!.width,
  )
}

test('a guest can join from home after the host turns off the default rated setting', async ({
  page,
  browser,
}) => {
  const other = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    const { handle } = await register(page)
    await page.goto('/')
    await button(page, '部屋を作る').click()
    await expect(page.getByText('レート戦', { exact: true })).toBeVisible()
    await other.goto('/')
    const row = other.locator('main .room').filter({ hasText: handle })
    await expect(row.getByRole('button', { name: '観戦' })).toBeVisible()
    await button(page, '設定を変更').click()
    const ranked = page.getByRole('dialog').getByLabel('レート戦')
    await expect(ranked).toBeChecked()
    await ranked.uncheck()
    await button(page, '設定を保存').click()
    await row.getByRole('button', { name: '参加', exact: true }).click()
    await expect(other).toHaveURL(page.url())
    await expect(button(other, '準備完了')).toBeVisible()
    await expect(button(page, 'ゲストを外す')).toBeEnabled()
    await expect(page.getByRole('log', { name: 'チャットの履歴' })).toBeVisible()
    await expect(page.getByText('対局者を通報')).toHaveCount(0)
    await button(other, '退室').click()
    await button(page, '退室').click()
  } finally {
    await other.close()
  }
})

test('home lookups survive registration without counting as primes played in a game', async ({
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
  await expect(dialog).not.toContainText('初めて出した素数')
  await expect(dialog).toContainText('4通り')
  await page.keyboard.press('Escape')
  await expect(link(page, '夜空ビュー')).toHaveCount(0)
  await expect(link(page, '対局履歴')).toBeVisible()
  await link(page, '夜空').click()
  const map = button(page, 'ウラムの螺旋で数を選ぶ')
  await expect(map).toBeVisible()
  await expect(link(page, '対局履歴')).toHaveCount(0)
  await page.getByLabel('表示する星').selectOption('met')
  await map.press('-')
  await map.press('-')
  await map.press('ArrowRight')
  await expect(page.getByRole('region', { name: '星の詳細' })).toContainText('調べた')
  await button(page, '図鑑で見る').click()
  await expect(dialog.getByRole('heading', { name: '1213', exact: true })).toBeVisible()
  await page.keyboard.press('Escape')
  await fits(page)
})

test('profile icon previews a square crop, saves across sessions and restores the text icon', async ({
  page,
  browser,
}) => {
  await page.addInitScript(() => {
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({ textSize: 140, theme: 'dark', accent: '#dfa733' }),
    )
  })
  const { handle } = await register(page)
  await link(page, '編集').click()
  const picker = page.getByLabel('アイコン画像')
  const preview = page.locator('main .avatar')
  const image = preview.locator('img')
  const error = page.locator('main [role=alert]')
  await page.getByLabel('文字アイコン（2文字以内）').fill('QK')
  await expect(preview).toHaveText('QK')
  const invalid = Buffer.from('<svg/>')
  await picker.setInputFiles({ name: 'bad.svg', mimeType: 'image/svg+xml', buffer: invalid })
  await expect(error).toContainText('この形式は使えません')
  await picker.setInputFiles({ name: 'bad.png', mimeType: 'image/png', buffer: invalid })
  await expect(error).toContainText('読み込めませんでした')
  await picker.setInputFiles({
    name: 'big.png',
    mimeType: 'image/png',
    buffer: Buffer.alloc(5242881),
  })
  await expect(error).toContainText('5MB以内')
  await expect(preview).toHaveText('QK')

  const fixture = await page.evaluate(() => {
    const canvas = document.createElement('canvas')
    canvas.width = 512
    canvas.height = 256
    const ctx = canvas.getContext('2d')!
    ctx.fillStyle = 'red'
    ctx.fillRect(0, 0, 512, 256)
    ctx.fillStyle = 'blue'
    ctx.fillRect(128, 0, 256, 256)
    return canvas.toDataURL().split(',')[1]
  })
  const dialog = page.waitForEvent('filechooser')
  await button(page, '画像を選ぶ').press('Enter')
  const chooser = await dialog
  await chooser.setFiles({
    name: 'wide.png',
    mimeType: 'image/png',
    buffer: Buffer.from(fixture, 'base64'),
  })
  await expect(image).toHaveAttribute('src', /^data:image\/png/)
  await expect(error).toHaveCount(0)
  await expect(page.locator('header .avatar img')).toHaveCount(0)
  for (const width of [360, 767, 768, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    await fits(page)
  }
  await button(page, '保存').click()
  await expect(page).toHaveURL(/#\/user$/)
  await expect(image).toHaveAttribute('src', /^\/api\/icons\//)
  const url = (await image.getAttribute('src'))!
  await page.reload()
  await expect(page.locator('header .avatar img')).toHaveAttribute('src', url)
  await expect(image).toHaveJSProperty('naturalWidth', 128)
  expect(
    await image.evaluate((img: HTMLImageElement) => {
      const ctx = document.createElement('canvas').getContext('2d')!
      ctx.drawImage(img, 0, 0)
      return Array.from(ctx.getImageData(4, 64, 1, 1).data)
    }),
  ).toEqual([0, 0, 255, 255])
  const other = await browser.newPage({ viewport: { width: 360, height: 800 } })
  try {
    await other.goto('/#/user/' + handle)
    const publicIcon = other.locator('main .avatar')
    await expect(publicIcon.locator('img')).toHaveJSProperty('naturalHeight', 128)
    await link(page, '編集').click()
    await button(page, '画像を外す').press('Enter')
    await expect(preview).toHaveText('QK')
    await link(page, 'キャンセル').click()
    await expect(image).toHaveAttribute('src', url)
    await link(page, '編集').click()
    await button(page, '画像を外す').click()
    await button(page, '保存').click()
    await expect(publicIcon).toHaveText('QK')
    await expect(page.locator('header .avatar')).toHaveText('QK')
  } finally {
    await other.close()
  }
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
    await expect(other.getByRole('heading', { name: 'レート' })).toBeVisible()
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
    const { handle } = await register(page)
    await operation(page, 'users.edit', {
      name: handle,
      iconRgba: Buffer.alloc(65536, 255).toString('base64'),
    })
    await page.goto('/#/play')
    await button(page, '部屋を作る').click()
    await button(page, '設定を変更').click()
    const config = page.getByRole('dialog')
    await config.getByLabel('先手').selectOption({ index: 1 })
    await config.getByLabel('時計').selectOption('fischer')
    await expect(config.getByLabel('レート戦')).toBeChecked()
    const reveal = config.getByLabel('観戦者に手札を公開')
    await expect(reveal).not.toBeChecked()
    await reveal.press('Space')
    await expect(config.getByLabel('レート戦')).toBeChecked()
    await button(page, '設定を保存').click()
    await button(page, 'botを追加').click()
    await watch.addInitScript(() => {
      localStorage.setItem(
        'qk.v1.prefs',
        JSON.stringify({ textSize: 140, cardSize: 140, theme: 'dark' }),
      )
    })
    await watch.goto(page.url().replace('/room/', '/watch/'))
    await expect(watch.locator('main .avatar img')).toHaveJSProperty('naturalWidth', 128)
    await expect(watch.getByText('観戦者に手札を公開', { exact: true })).toBeVisible()
    const chat = watch.getByRole('log', { name: 'チャットの履歴' })
    await expect(chat).toBeVisible()
    await expect(watch.getByLabel('メッセージ', { exact: true })).toHaveCount(0)
    await button(page, '対局開始').click()
    await expect(watch.getByRole('timer')).toBeVisible()
    // The spectator can enter the game while the player still sees the waiting-room chat.
    await expect(button(page, '1枚引く')).toBeEnabled()
    const hands = watch.getByRole('group', { name: /の公開手札/ })
    const portrait = watch.getByRole('region', { name: '対局者' }).locator('.avatar img')
    await expect(portrait).toHaveJSProperty('naturalWidth', 128)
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
      await expect(portrait).toHaveCount(flag === 'n' ? 0 : 1)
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
      await expect(p.getByText('レート戦', { exact: true })).toBeVisible()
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

test('in-person event runs from enrollment to final standings', async ({ page, browser }) => {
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
    await link(page, '審判・記録').click()
    await expect(button(page, '審判+記録')).toHaveAttribute('aria-pressed', 'true')
    const winner = await page.getByLabel('第1席の名前').inputValue()
    await button(page, '対局を始める').click()
    await page.getByLabel('宣言された数または式').fill('QK')
    await button(page, '判定する').click()
    await page.getByLabel('上がり', { exact: true }).check()
    await button(page, '記録する').click()
    await button(page, '1位を選ぶ').click()
    await button(page, '大会に結果を登録').click()
    await expect(page.locator('main')).toContainText('大会結果は登録済みです。')
    await expect(page.locator('main')).not.toContainText(/承認|控え/)
    await expect(button(page, '数譜を保存')).toBeVisible()
    await link(page, '大会に戻る').click()
    await expect(other.getByRole('columnheader', { name: '順位' })).toBeVisible()
    await expect(other.locator('tbody tr').first()).toContainText(winner)
    await fits(other)
    await expect(button(page, 'PDF')).toHaveCount(0)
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

test('all games shows finished public tables and keeps filters after review', async ({
  page,
  browser,
}) => {
  const other = await browser.newPage()
  const viewer = await browser.newPage()
  try {
    const host = await register(page)
    const guest = await register(other)
    await operation(page, 'users.edit', { name: '素数の対局者', icon: '', bio: '', favorite: '' })
    const { id } = await operation(page, 'play.create')
    await operation(page, 'play.config', { id, config: { first: 0, ranked: true } })
    await operation(other, 'play.join', { id })
    const { setupRevision } = await operation(other, 'play.room', { id })
    await operation(other, 'play.ready', { id, ready: true, setupRevision })
    await operation(page, 'play.start', { id })
    await operation(page, 'play.action', { id, index: 0, action: { id: 'pass' } })
    await operation(other, 'play.leave', { id })
    const solo = await operation(page, 'play.solo', { level: 1, settings: { handSize: 5 } })
    await operation(page, 'play.leave', solo)
    await page.goto('/#/guide/review')
    const steps = page.locator('main ol')
    await expect(steps).toContainText('「局後検討」を開きます')
    await expect(steps).toContainText('「次の手を隠して考える」にチェック')
    await steps.getByRole('link', { name: '対局履歴' }).click()
    const filters = page
      .locator('details')
      .filter({ has: page.getByText('絞り込み', { exact: true }) })
    await expect(page.getByRole('article')).toHaveCount(2)
    await expect(filters.getByLabel('開始日')).toBeHidden()
    await filters.locator('summary').press('Enter')
    const rating = filters.getByLabel('レート戦')
    await rating.selectOption('casual')
    await expect(page.getByRole('article')).toHaveCount(1)
    await expect(page.getByRole('article').getByRole('link')).toHaveAttribute(
      'href',
      '#/replay/' + solo.id,
    )
    await rating.selectOption('rated')
    await expect(page.getByRole('article').getByRole('link')).toHaveAttribute(
      'href',
      '#/replay/' + id,
    )
    await rating.selectOption('')
    await expect(filters.getByLabel('開始日', { exact: true })).toBeVisible()
    await expect(filters.getByLabel('終了日', { exact: true })).toBeVisible()
    await expect(filters.getByRole('combobox', { name: '結果' })).toBeVisible()
    await filters.getByRole('combobox', { name: '対戦相手' }).selectOption('bot')
    const personal = page.getByRole('article')
    await expect(personal).toHaveCount(1)
    await expect(personal.getByText('公開', { exact: true })).toBeVisible()
    await expect(personal).toContainText('2人戦')
    await expect(personal).not.toContainText('botあり')
    await expect(personal).toContainText('自分')
    await expect(personal.getByRole('link')).toHaveAttribute('href', '#/replay/' + solo.id)
    await expect(page.getByRole('heading', { name: '対局履歴を書き出す' })).toBeVisible()
    await expect(button(page, 'JSONを保存')).toBeEnabled()
    await expect(page.getByRole('button', { name: /推薦/ })).toHaveCount(0)

    await viewer.addInitScript(() => {
      localStorage.setItem(
        'qk.v1.prefs',
        JSON.stringify({ textSize: 140, cardSize: 140, theme: 'dark' }),
      )
    })
    await viewer.goto('/#/history')
    const tabs = viewer.getByRole('navigation', { name: '対局履歴' })
    await expect(tabs.getByRole('link')).toHaveText(['自分の対局', 'すべての対局'])
    await expect(viewer.getByText('まだ対局していません。')).toBeVisible()
    await expect(viewer.getByText('0局', { exact: true })).toBeVisible()
    await expect(viewer.getByRole('searchbox')).toHaveCount(0)
    await tabs.getByRole('link', { name: 'すべての対局' }).press('Enter')
    await expect(viewer).toHaveURL(/#\/history\/all$/)
    await viewer.getByText('絞り込み', { exact: true }).press('Enter')
    await expect(viewer.getByRole('combobox', { name: '対戦相手' })).toBeVisible()
    await expect(viewer.getByRole('combobox', { name: '結果' })).toHaveCount(0)
    const games = viewer.getByRole('article').filter({ hasText: host.handle })
    await expect(games).toHaveCount(2)
    await expect(games.locator(`a[href="#/replay/${solo.id}"]`)).toBeVisible()
    const game = games.filter({ hasText: guest.handle })
    await expect(game).toContainText('2人戦')
    await expect(game).not.toContainText('対人')
    await expect(game).toContainText('1ターン')
    await expect(game).toContainText('場なし')
    await expect(game.getByRole('listitem').first()).toContainText(
      /1位.*素数の対局者.*@.*レート.*\d+（\+\d+）/,
    )
    await expect(game.getByRole('listitem').last()).toContainText(guest.handle)
    await expect(game.getByRole('listitem').last()).toContainText('途中退出')
    await expect(game.getByRole('link')).toHaveAttribute('href', '#/replay/' + id)
    await expect(viewer.locator('main')).not.toContainText(
      /殿堂|推薦|しおり|取り込み|対局履歴を書き出す|数・札・戦術で探す|札出し/,
    )
    await viewer.getByLabel('プレイヤー名・IDで検索').fill('@' + host.handle)
    const opening = viewer.getByLabel('最初の場の枚数')
    await opening.fill('4')
    await expect(viewer.getByText('該当する対局はありません。')).toBeVisible()
    await expect(button(viewer, '条件をすべて解除')).toBeVisible()
    await opening.clear()
    await expect(game).toBeVisible()
    for (const width of [360, 767, 768, 1280]) {
      await viewer.setViewportSize({ width, height: 820 })
      await fits(viewer)
    }
    await game.getByRole('link', { name: '局後検討' }).press('Enter')
    await expect(viewer.getByRole('heading', { name: '本譜の次の手' })).toBeVisible()
    await viewer.getByLabel('次の手を隠して考える').check()
    await button(viewer, '次の手と候補を見る').click()
    await expect(viewer.getByRole('heading', { name: '本譜の次の手' })).toBeVisible()
    await expect(viewer.locator('main')).not.toContainText('しおり')
    await viewer.goBack()
    await expect(viewer.getByLabel('プレイヤー名・IDで検索')).toHaveValue('@' + host.handle)
    await expect(game).toBeVisible()
    await viewer.goto('/#/math')
    await expect(viewer.getByRole('navigation', { name: '素数判定' })).not.toContainText('取り込む')
    for (const path of ['import', 'import/example', 'records', 'records/example']) {
      await viewer.goto('/#/math/' + path)
      await expect(viewer.getByLabel('数または式')).toBeVisible()
      await expect(viewer.locator('main textarea, main input[type=file]')).toHaveCount(0)
    }
  } finally {
    await viewer.close()
    await other.close()
  }
})

test('history pages show the opening fields and filter across public batches', async ({ page }) => {
  const games = Array.from({ length: 103 }, (_, n) => ({
    id: 'game' + n,
    at: Date.now() - n * 1000,
    label: '素数大富豪',
    preset: 'standard',
    official: true,
    public: true,
    turns: n + 12,
    fields: [
      { cards: n === 102 ? 7 : 4, turns: 3 },
      { cards: 3, turns: 1 },
      { cards: 5, turns: 3 },
    ],
    moreFields: n !== 102,
    players: ['対局者A', '対局者B'].map((name, i) => ({
      name,
      handle: name,
      id: name,
      rank: i + 1,
      rating: 2451,
      delta: -123,
    })),
  }))
  await page.routeWebSocket('**/api/ws', (client) => {
    const server = client.connectToServer()
    client.onMessage((frame) => {
      if (typeof frame !== 'string') return server.send(frame)
      const { id, op, data } = JSON.parse(frame)
      if (op !== 'stats.history') return server.send(frame)
      const sorted = data.filter?.sort === 'turns' ? games.slice().reverse() : games
      const first = sorted.findIndex((g) => g.id === data.before) + 1
      const rows = sorted
        .slice(first)
        .filter((g) => !data.firstCards || g.fields[0].cards === data.firstCards)
      client.send(JSON.stringify({ id, ok: true, data: rows.slice(0, 100) }))
    })
  })
  await page.addInitScript(() =>
    localStorage.setItem('qk.v1.prefs', JSON.stringify({ textSize: 140, theme: 'dark' })),
  )
  await page.goto('/#/history/all')
  const rows = page.getByRole('article')
  const pages = page.getByRole('navigation', { name: '対局一覧のページ送り（上）' })
  const next = pages.getByRole('button', { name: '次へ' })
  const previous = pages.getByRole('button', { name: '前へ' })
  await expect(rows).toHaveCount(30)
  await expect(rows.first()).toContainText('12ターン')
  await expect(rows.first()).toContainText('4枚×3→3枚×1→5枚×3…')
  for (const width of [360, 767, 768, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    await fits(page)
  }
  const first = rows.first()
  const label = (await first.getByText('素数大富豪').boundingBox())!
  const format = (await first.getByText('非レート戦').boundingBox())!
  const date = (await first.locator('time').boundingBox())!
  const fields = (await first.locator('.fields').boundingBox())!
  expect(format.x).toBeGreaterThan(label.x + label.width)
  expect(format.y).toBeLessThan(label.y + label.height)
  expect(date.x).toBe(label.x)
  expect(date.y).toBeGreaterThan(label.y)
  expect(fields.x).toBe(format.x)
  expect(fields.y).toBe(date.y)
  await expect(previous).toBeDisabled()
  for (const n of [30, 60, 90]) {
    await next.press('Enter')
    await expect(rows.first().getByRole('link')).toHaveAttribute('href', '#/replay/game' + n)
  }
  await expect(rows).toHaveCount(13)
  await expect(pages).toContainText('4 / 4')
  await expect(next).toBeDisabled()
  await previous.click()
  await expect(rows.first()).toContainText('72ターン')
  await page.getByText('絞り込み', { exact: true }).click()
  await page.getByLabel('最初の場の枚数').fill('7')
  await expect(rows).toHaveCount(1)
  await expect(rows.first()).toContainText('7枚×3→3枚×1→5枚×3')
  await expect(rows.first()).not.toContainText('…')
  await button(page, '条件をすべて解除').click()
  await expect(pages).toContainText('1 ページ')
  await page.getByLabel('並べ方').selectOption('turns')
  await expect(rows.first()).toContainText('114ターン')
  await link(page, '自分の対局').click()
  await expect(pages).toContainText('1 ページ')
  await expect(page.locator('.totals')).toContainText('100局以上')
  const download = page.waitForEvent('download')
  await button(page, 'JSONを保存').click()
  const file = await (await download).path()
  const saved = JSON.parse(await readFile(file, 'utf8'))
  expect(saved.games.map((g: { id: string }) => g.id)).toEqual(games.map((g) => g.id))
  await next.click()
  await expect(rows.first()).toContainText('42ターン')
  await page.getByText('絞り込み', { exact: true }).click()
  await page.getByLabel('最初の場の枚数').fill('4')
  await expect(pages).toContainText('1 ページ')
  await expect(rows.first()).toContainText('12ターン')
})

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
    await page.getByText('絞り込み', { exact: true }).click()
    await page.getByLabel('レート戦').selectOption('rated')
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

test('personal frequencies count only moves in matches', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await register(page)
  await page.goto('/#/stats/numbers')
  await expect(page.getByText('まだ対局していません。')).toBeVisible()
  await expect(page.getByText('記録はありません。')).toHaveCount(0)
  await button(page, 'サイト全体を見る').press('Enter')
  await expect(page.getByLabel('集計範囲')).toHaveValue('all')
  await page.getByLabel('集計範囲').selectOption('me')
  await expect(button(page, 'サイト全体を見る')).toBeVisible()
  await page.goto('/#/stats/awards')
  await expect(page.getByRole('heading', { name: /獲得済み.*0.*[1-9]/ })).toBeVisible()
  await expect(page.locator('main')).not.toContainText(/未獲得|取得率 —/)
  await operation(page, 'math.mark', { kind: 'lookup', number: '1213' })
  const room = await operation(page, 'play.solo', {
    level: 1,
    settings: { handSize: 1, deck: '2*3', jokers: 0 },
  })
  const { eventView } = await operation(page, 'play.room', room)
  await operation(page, 'play.action', {
    ...room,
    index: 0,
    action: { id: 'play', cards: { cards: [eventView.hands[0][0].id] } },
  })
  await page.goto('/#/stats/numbers')
  await expect(page.getByRole('heading', { name: 'よく出す素数' })).toBeVisible()
  await expect(page.locator('main')).not.toContainText(/出現頻度に含める記録|対面|自己申告/)
  await expect(button(page, '1213')).toHaveCount(0)
  await expect(button(page, '3')).toBeVisible()
  await expect(page.locator('main')).toContainText('1局')
  await fits(page)
  await page.getByRole('combobox', { name: '対局の種類' }).selectOption('rated')
  await expect(button(page, '3')).toHaveCount(0)
  await expect(page.getByRole('heading', { name: 'よく出す素数' })).toHaveCount(0)
  await expect(page.getByText(/条件に合う対局はありません/)).toBeVisible()
  await expect(page.locator('main')).not.toContainText(/対面|自己申告/)
  await page.getByLabel('対局の種類').selectOption('')
  await expect(button(page, '3')).toBeVisible()
})

test('withdrawing book access removes the previous encounter from an open dialog', async ({
  page,
  browser,
}) => {
  const visitor = await browser.newPage()
  try {
    const owner = await register(page)
    const room = await operation(page, 'play.create')
    await operation(page, 'play.config', { ...room, config: { first: 0 } })
    await operation(page, 'play.bot', { ...room, level: 1 })
    await operation(page, 'play.start', room)
    const { eventView } = await operation(page, 'play.room', room)
    const { id } = eventView.hands[0].find((c: { card: string }) => !/^[AX]/.test(c.card))
    await operation(page, 'play.action', {
      ...room,
      index: 0,
      action: { id: 'play', cards: { cards: [id] } },
    })
    await operation(page, 'play.leave', room)
    await visitor.goto('/#/stats/book/' + owner.handle)
    await expect(visitor.getByRole('link', { name: /^素数の早見表/ })).toHaveAttribute(
      'href',
      '#/stats/primes/' + owner.handle,
    )
    await visitor.locator('button.item').first().click()
    const dialog = visitor.getByRole('dialog')
    await expect(dialog).toContainText('最初の出会い')
    await page.goto('/#/user/privacy')
    await page.getByRole('combobox', { name: '図鑑', exact: true }).selectOption('private')
    await button(page, '保存').click()
    await expect(dialog).toContainText('非公開です')
    await expect(dialog).not.toContainText('最初の出会い')
    await expect(dialog).not.toContainText(/対局で出した|誤宣言|相手が出した/)
    await visitor.keyboard.press('Escape')
    await expect(visitor.locator('main')).toContainText('非公開です')
    await expect(visitor.locator('button.item')).toHaveCount(0)
  } finally {
    await visitor.close()
  }
})

test('account settings show the internal ID immediately and keep withdrawal collapsed', async ({
  page,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem('qk.v1.prefs', JSON.stringify({ textSize: 140, theme: 'dark' })),
  )
  await register(page)
  await page.goto('/#/user/settings')
  await expect(page.getByRole('heading', { name: 'アカウントの内部ID' })).toBeVisible()
  await expect(page.locator('main code')).toBeVisible()
  await expect(button(page, 'コピー')).toBeVisible()
  await expect(page.locator('details code')).toHaveCount(0)
  await expect(page.getByLabel('退会してアカウントを削除します')).toBeHidden()
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 800 })
    await fits(page)
  }
})

test('offline account settings discard credentials and wait for the current session', async ({
  page,
  context,
}) => {
  const user = await register(page)
  await page.goto('/#/user/settings')
  const email = page.getByLabel('メールアドレス', { exact: true })
  const password = page.getByLabel('現在のパスワード', { exact: true })
  const offline = page.getByText('再接続するとアカウント画面を表示します。')
  await expect(email).toHaveValue(user.email)
  await email.fill('edited@example.invalid')
  await password.fill(user.password)
  try {
    await context.setOffline(true)
    await expect(offline).toBeVisible()
    await expect(page.locator('main input, main code')).toHaveCount(0)
    await context.setOffline(false)
    await expect(email).toHaveValue(user.email)
    await expect(password).toHaveValue('')

    await context.setOffline(true)
    await expect(offline).toBeVisible()
    await context.clearCookies()
    await context.setOffline(false)
    await expect(button(page, 'メールアドレスでログイン')).toBeVisible()
    await expect(email).toHaveCount(0)
    await expect(page.locator('main')).not.toContainText(user.handle)
  } finally {
    await context.setOffline(false)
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

async function mockPrimePlays(page: Page, plays: Record<string, string[]>) {
  await page.routeWebSocket('**/api/ws', (client) => {
    const server = client.connectToServer()
    client.onMessage((frame) => {
      if (typeof frame !== 'string') return server.send(frame)
      const { id, op, data } = JSON.parse(frame)
      if (op !== 'stats.book') return server.send(frame)
      const at = Date.now()
      const filter = data.filter ?? {}
      const entries = Object.entries(plays).map(([number, recipes]) => ({
        number,
        prime: true,
        count: recipes.length,
        first: at,
        firstKind: 'play',
        last: at,
        hnp: true,
        discovery: false,
        kinds: ['play'],
        recipes,
      }))
      const matches = entries.filter(
        (e) =>
          (!filter.size || filter.size === e.number.length) &&
          (!filter.cards || e.recipes.some((r) => r.length === filter.cards)) &&
          !filter.excludePlayed,
      )
      const offset = filter.offset ?? 0
      const book = {
        matched: matches.length,
        entries: matches.slice(offset, offset + 36),
        sizes: [...new Set(entries.map((e) => e.number.length))],
        cards: [...new Set(entries.flatMap((e) => e.recipes.map((r) => r.length)))],
        found: entries.length,
        discoveries: 0,
        played: entries.flatMap((e) => e.recipes.map((r) => [e.number, r])),
      }
      // Retain the server's full list of two-card targets.
      pending.set(id, book)
      server.send(frame)
    })
    const pending = new Map<number, object>()
    server.onMessage((frame) => {
      if (typeof frame !== 'string') return client.send(frame)
      const reply = JSON.parse(frame)
      if (!pending.has(reply.id)) return client.send(frame)
      Object.assign(reply.data, pending.get(reply.id))
      pending.delete(reply.id)
      reply.data.missing = reply.data.missing.filter(
        (n: string) => !plays[n]?.some((recipe) => recipe.length <= 2 && !recipe.includes('X')),
      )
      client.send(JSON.stringify(reply))
    })
  })
}

test('the book counts short primes once and keeps filters visible on the overview', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await mockPrimePlays(page, { '11': ['J'], '113': ['AK'] })
  await page.goto('/#/stats/book')
  const size = page.getByRole('combobox', { name: '十進数の桁数' })
  const cards = page.getByRole('combobox', { name: '実戦で出した枚数' })
  await expect(size).toBeVisible()
  await expect(cards).toBeVisible()
  await expect(page.locator('.overview')).toContainText(/実戦で出した素数\s*2\s*種類/)
  await expect(page.locator('main')).not.toContainText('未達成')
  const entries = page.locator('button.item')
  await size.selectOption('3')
  await expect(entries).toHaveCount(1)
  await expect(entries).toContainText('113')
  await cards.selectOption('1')
  await expect(page.getByText('該当する数はありません。')).toBeVisible()
  await button(page, '絞り込みを解除').click()
  await expect(entries).toHaveCount(2)
  await expect(entries.first()).toContainText('実戦で出した')
  await page.getByLabel('実戦で出した素数を除く').check()
  await expect(entries).toHaveCount(0)
  await page.getByLabel('図鑑の範囲').selectOption('all')
  await expect(page.getByLabel('発見された素数を除く')).toBeChecked()
  await page.getByLabel('図鑑の範囲').selectOption('me')
  const progress = page.getByRole('link', { name: /^素数の早見表/ })
  await expect(progress).toContainText('2枚以下の素数 2% （1/38）')
  await progress.press('Enter')
  await expect(page).toHaveURL(/#\/stats\/primes$/)
  await expect(button(page, 'Jで11 この並びで達成')).toBeVisible()
  await expect(button(page, 'AとKで113 この並びで達成 達成率の対象外')).toBeVisible()
  await expect(button(page, 'AとAで11 別の並びで達成')).toHaveCSS('border-top-style', 'dashed')
  await expect(button(page, 'Jと3で113 別の並びで達成 達成率の対象外')).toHaveCSS(
    'border-top-style',
    'dashed',
  )
  await expect(page.getByRole('progressbar', { name: '2枚以下の素数' })).toHaveAttribute(
    'value',
    '1',
  )
  const remaining = page.getByRole('region', { name: '未達成の素数' })
  await expect(remaining.getByRole('button')).toHaveCount(37)
  await expect(remaining.getByRole('button', { name: /^(11|113)$/ })).toHaveCount(0)
  await fits(page)
})

test('only the larger prime counts, while both orders remain in the chart', async ({ page }) => {
  await mockPrimePlays(page, { '37': ['37'] })
  await page.goto('/#/stats/primes')
  const remaining = page.getByRole('region', { name: '未達成の素数' })
  await expect(button(page, '3と7で37 この並びで達成 達成率の対象外')).toBeVisible()
  await expect(button(page, '7と3で73 未達成')).toBeVisible()
  await expect(page.getByText(/全42種類/)).toBeVisible()
  for (const total of [38, 220, 1101]) {
    const choice = page.getByRole('button', { name: new RegExp('0% （0/' + total + '）') })
    await choice.click()
    await expect(remaining).toContainText('未達成の素数（' + total + '種類）')
    await expect(remaining.getByRole('button', { name: '37', exact: true })).toHaveCount(0)
    await expect(remaining.getByRole('button', { name: '73', exact: true })).toBeVisible()
  }
  await expect(page).toHaveURL('/#/stats/primes')
})

test('three- and four-card charts count distinct primes within the selected limit', async ({
  page,
}) => {
  await mockPrimePlays(page, {
    '13': ['K', 'A3'],
    '113': ['X3'],
    '1213': ['A2K', 'A2A3'],
    '1117': ['AAA7'],
    '13111211': ['KJQJ'],
  })
  await page.goto('/#/stats/book')
  const chart = page.getByRole('link', { name: /^素数の早見表/ })
  await expect(chart).toContainText('2枚以下の素数 2% （1/38）')
  await expect(chart).toContainText('3枚以下の素数 0.9% （2/220）')
  await expect(chart).toContainText('4枚以下の素数 0.27% （3/1101）')
  await chart.press('Enter')
  await expect(page.getByRole('heading', { name: '自分の素数の早見表' })).toBeVisible()
  await button(page, '3枚以下の素数 0.9% （2/220）').press('Enter')
  await expect(page.getByRole('progressbar', { name: '3枚以下の素数' })).toHaveAttribute(
    'value',
    '2',
  )
  const remaining = page.getByRole('region', { name: '未達成の素数' })
  await expect(remaining).toContainText('未達成の素数（218種類）')
  await expect(remaining.getByRole('combobox')).toHaveCount(0)
  await expect(button(page, '3を付けて113 未達成 達成率の対象外')).toBeVisible()
  const prefix = page
    .getByRole('group', { name: '3枚3桁の素数' })
    .locator('.group')
    .filter({ hasText: '43:' })
  await expect(prefix.getByRole('button')).toHaveText(['1', '3', '9'])
  await prefix.getByRole('button', { name: '1を付けて431 未達成' }).press('Enter')
  await expect(page.getByRole('dialog')).toContainText('431')
  await page.keyboard.press('Escape')
  await button(page, '4桁').click()
  await expect(button(page, 'A2Kで1213 この並びで達成')).toHaveText('A2K')
  await expect(button(page, 'QA3で1213 別の並びで達成')).toBeVisible()
  await expect(button(page, 'JA7で1117 未達成 達成率の対象外')).toBeVisible()
  await button(page, '6桁').click()
  await expect(page.getByRole('group', { name: '3枚6桁の素数' }).getByRole('button')).toHaveCount(
    10,
  )
  await button(page, '2枚以下の素数 2% （1/38）').click()
  await expect(page.getByRole('group', { name: '十進数の桁数' })).toHaveCount(0)
  await expect(button(page, 'Kで13 この並びで達成')).toBeVisible()
  await expect(button(page, 'Aと3で13 この並びで達成')).toBeVisible()
  await expect(button(page, 'QとKで1213 未達成')).toBeVisible()
  await page.getByLabel('図鑑の範囲').selectOption('all')
  await button(page, '4枚以下の素数 0.27% （3/1101）').click()
  await expect(page).toHaveURL('/#/stats/primes')
  await expect(page.getByRole('heading', { name: 'サイト全体の素数の早見表' })).toBeVisible()
  await expect(remaining).toContainText('未達成の素数（1098種類）')
  await expect(remaining.getByRole('combobox')).toHaveCount(0)
  await expect(button(page, '7を付けて1117 この並びで達成 達成率の対象外')).toBeVisible()
  await expect(button(page, '3を付けて1213 この並びで達成')).toBeVisible()
  await page.getByRole('group', { name: '先頭の数字' }).getByRole('button', { name: '9' }).click()
  await expect(page.getByRole('group', { name: '4枚4桁の素数' }).getByRole('button')).toHaveCount(
    92,
  )
  await button(page, '5桁').click()
  const faces = page.getByRole('group', { name: '絵札の組み合わせ' })
  await faces.getByRole('button', { name: 'K' }).click()
  await expect(page.getByRole('group', { name: '4枚5桁の素数' }).getByRole('button')).toHaveCount(
    417,
  )
  await button(page, '6桁').click()
  await faces.getByRole('button', { name: 'QK' }).click()
  await expect(page.getByRole('group', { name: '4枚6桁の素数' }).getByRole('button')).toHaveCount(
    90,
  )
  await button(page, '7桁').click()
  const seven = page.getByRole('group', { name: '4枚7桁の素数' }).locator('.group')
  await expect(seven.filter({ hasText: 'TTQ:' }).getByRole('button')).toHaveText([
    'QTT3',
    'TQT3',
    'TTQ9',
  ])
  await expect(seven.filter({ hasText: 'TQQ:' })).toContainText('QQT3')
  await expect(remaining).toContainText('未達成の素数（1098種類）')
  await button(page, '8桁').click()
  await button(page, 'KJQJで13111211 この並びで達成').press('Enter')
  await expect(page.getByRole('dialog')).toContainText('13111211')
  await page.keyboard.press('Escape')
  await remaining.getByRole('button', { name: /さらに表示/ }).click()
  const numbers = await remaining.locator('button.num').allTextContents()
  expect(numbers.length).toBeGreaterThan(60)
  expect(numbers).toEqual([...new Set(numbers)].sort((a, b) => Number(a) - Number(b)))
  expect(numbers).not.toContain('113')
  expect(numbers).toContain('131')
  expect(numbers).not.toContain('13')
  await fits(page)
})

test('a custom AA deck against a bot stays self-reported after guest registration', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 760 })
  await page.goto('/#/stats')
  await expect(link(page, '2枚素数表')).toHaveCount(0)
  await page.getByRole('link', { name: /^素数の早見表/ }).click()
  const chart = page.getByRole('table', { name: /先頭と末尾の札/ })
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
    action: { id: 'play', cards: { cards: eventView.hands[0].map((c: { id: number }) => c.id) } },
  })
  const guest = await operation(page, 'stats.book')
  expect(guest.entries[0]).toMatchObject({ number: '11', hnp: false })
  expect(guest.missing).toContain('11')
  const guestAwards = await operation(page, 'stats.awards')
  expect(guestAwards.every((a: { at: number | null }) => a.at === null)).toBe(true)
  await register(page)
  const registered = await operation(page, 'stats.book')
  expect(registered.entries[0]).toMatchObject({ number: '11', hnp: false, kinds: ['custom'] })
  expect(registered.missing).toContain('11')
  await page.goto('/#/stats/awards')
  await expect(page.getByRole('heading', { name: /獲得済み.*\/ 23/ })).toBeVisible()
  await expect(page.getByText(/ルールを調整した対局やbot戦/)).toBeVisible()
  await expect(page.getByRole('heading', { name: '？？？' })).toHaveCount(2)
  await expect(page.getByRole('heading', { name: 'グロタンディーク' })).toBeVisible()
  for (const name of ['初めての出会い', '瞬殺', 'ノードロー', '初勝利']) {
    await expect(page.locator('.panel').filter({ hasText: name })).toContainText('獲得済み')
  }
  await fits(page)
  const practice = await operation(page, 'play.practice', {
    position: { hands: [['A', 'K'], ['3']], deck: [], turn: 0, settings: {}, revolution: false },
    level: 1,
    seat: 0,
  })
  const table = await operation(page, 'play.room', practice)
  await operation(page, 'play.action', {
    ...practice,
    index: 0,
    action: {
      id: 'play',
      cards: { cards: table.eventView.hands[0].map((c: { id: number }) => c.id) },
    },
  })
  await page.goto('/#/stats/pairs')
  const remaining = page.getByRole('region', { name: '未達成の素数' })
  await expect(remaining.getByRole('button')).toHaveCount(38)
  await expect(remaining.getByRole('button', { name: '113', exact: true })).toHaveCount(0)
  await expect(button(page, 'Jで11 未達成')).toBeVisible()
  await expect(button(page, 'Kで13 未達成')).toBeVisible()
  await expect(chart.getByRole('button', { name: 'AとAで11 未達成' })).toBeVisible()
  await expect(chart.getByRole('button', { name: 'AとKで113 未達成 達成率の対象外' })).toBeVisible()
  await expect(page.getByRole('progressbar', { name: '2枚以下の素数' })).toHaveAttribute(
    'max',
    '38',
  )
  await expect(page.getByRole('progressbar', { name: '2枚以下の素数' })).toHaveAttribute(
    'value',
    '0',
  )
  await expect(page.getByRole('progressbar', { name: '札の並び' })).toHaveCount(0)
  await expect(remaining.getByRole('combobox')).toHaveCount(0)
  await expect(remaining.getByRole('button', { name: '1213' })).toBeVisible()
  await chart.getByRole('button', { name: 'AとAで11 未達成' }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await expect(page.getByRole('dialog')).not.toContainText('初めて出した素数')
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
    await expect(button(peer, '通報')).toHaveCount(0)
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
    await operation(page, 'play.action', { ...room, index: 0, action: { id: 'pass' } })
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

test('clubs is the sixth user tab and profile menu link', async ({ page }) => {
  const { handle } = await register(page)
  const tabs = page.getByRole('navigation', { name: 'ユーザー' })
  const names = ['プロフィール', '編集', 'つながり', '公開範囲', 'アカウント', 'クラブ']
  await expect(tabs.getByRole('link')).toHaveText(names)
  await page.getByRole('link', { name: handle + 'のプロフィール' }).hover()
  await expect(page.locator('header').getByRole('list').getByRole('link')).toHaveText(names)
  await link(page, 'アカウント').press('Tab')
  await expect(link(page, 'クラブ')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/clubs$/)
  await expect(tabs.locator('[aria-current="page"]')).toHaveText('クラブ')
  await expect(button(page, 'クラブを作る')).toBeVisible()
  await link(page, 'プロフィール').click()
  await expect(tabs.locator('[aria-current="page"]')).toHaveText('プロフィール')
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
    await expect(link(applicant, 'クラブ')).toHaveAttribute('aria-current', 'page')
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
