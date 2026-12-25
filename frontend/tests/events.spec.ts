import { expect, test, type Browser, type Page } from './fixtures'
import { randomUUID } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { calendar } from '../src/events/calendar'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const select = (page: Page, name: string) => page.getByRole('combobox', { name, exact: true })
const roles = ['先鋒', '中堅', '大将']

async function fits(page: Page) {
  await page.evaluate(() => document.fonts.ready)
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
    page.viewportSize()!.width,
  )
}

async function register(page: Page) {
  const handle = 'club' + randomUUID().replaceAll('-', '').slice(0, 10)
  page.setDefaultTimeout(12_000)
  page.on('dialog', (d) => d.accept())
  await page.goto('/#/user/register')
  for (const [name, value] of [
    ['表示名', handle],
    ['ユーザーID', handle],
    ['メールアドレス', handle + '@example.invalid'],
    ['パスワード', randomUUID()],
  ]) {
    await page.getByLabel(name, { exact: true }).fill(value)
  }
  await button(page, '登録する').click()
  await expect(page).toHaveURL(/#\/user$/)
  return handle
}

async function clubs(
  browser: Browser,
  host: Page,
  run: (players: Page[], users: string[], names: string[]) => Promise<void>,
) {
  const players = [host]
  try {
    for (let i = 1; i < 6; i++) {
      players.push(
        await browser.newPage({
          viewport: i === 3 ? { width: 360, height: 780 } : { width: 1024, height: 800 },
        }),
      )
    }
    const users = await Promise.all(players.map(register))
    const names = ['東クラブ' + users[0], '西クラブ' + users[3]]
    for (const i of [0, 3]) {
      const manager = players[i]
      await manager.goto('/#/clubs')
      await button(manager, 'クラブを作る').click()
      await manager.getByLabel('クラブ名', { exact: true }).fill(names[i / 3])
      await button(manager, '作成').click()
      await expect(manager).toHaveURL(/#\/clubs\/[a-f0-9]+$/)
      for (const p of players.slice(i + 1, i + 3)) {
        await p.goto(manager.url())
        await button(p, '参加').click()
        await expect(button(p, '脱退')).toBeVisible()
      }
      await expect(manager.locator('tbody tr')).toHaveCount(3)
    }
    await run(players, users, names)
  } finally {
    await Promise.all(players.slice(1).map((p) => p.close()))
  }
}

async function enter(players: Page[], users: string[], onsite: boolean) {
  const host = players[0]
  await host.goto('/#/events/new')
  await host.getByLabel('大会名').fill('交流戦' + users[0])
  await select(host, '参加単位').selectOption({ label: 'クラブ団体戦（3人制）' })
  if (onsite) {
    await select(host, '会場').selectOption({ label: '対面' })
    await host.getByLabel('会場名').fill('第2会場')
  }
  await button(host, '大会を公開').click()
  await expect(host).toHaveURL(/#\/events\/[a-f0-9]+$/)
  const url = host.url()
  for (const i of [0, 3]) {
    const manager = players[i]
    if (i) await manager.goto(url)
    for (const [j, role] of roles.entries()) {
      await select(manager, role).selectOption({ label: users[i + j] })
    }
    await fits(manager)
    await button(manager, '出場順を登録').click()
    await expect(button(manager, 'チェックイン')).toBeVisible()
  }
  await expect(button(host, '大会開始')).toBeDisabled()
  return url
}

test('club tournament accepts a changed lineup and shows team and individual standings', async ({
  page,
  browser,
}) => {
  test.setTimeout(120_000)
  await clubs(browser, page, async (players, users, names) => {
    await enter(players, users, true)
    const other = players[3]
    await button(other, 'チェックイン').click()
    await expect(button(other, 'チェックイン取消')).toBeVisible()
    await other.getByText('選手を変更する', { exact: true }).click()
    await button(other, '先鋒を下へ').click()
    await button(other, '出場順を更新').click()
    await expect(button(other, 'チェックイン')).toBeVisible()
    await expect(button(other, '大会開始')).toHaveCount(0)
    for (const name of names) {
      await page
        .getByRole('article')
        .filter({ hasText: name })
        .getByRole('button', { name: '全員を受付' })
        .click()
    }
    await button(page, '大会開始').click()
    const boards = page.locator('main .board')
    await expect(boards).toHaveCount(3)
    await expect(boards.nth(0)).toContainText(users[4])
    await expect(boards.nth(1)).toContainText(users[3])
    await fits(other)
    const eventUrl = other.url()
    await other.locator('main .board').nth(1).getByRole('link', { name: '審判・記録' }).click()
    await expect(other.getByRole('heading', { name: /第2卓 中堅/ })).toBeVisible()
    await expect(button(other, '大会に結果を登録')).toHaveCount(0)
    await other.goto(eventUrl)
    for (const [seat, winner] of [users[0], users[1], users[5]].entries()) {
      const board = boards.nth(seat)
      await board.getByRole('combobox', { name: '勝者' }).selectOption({ label: winner })
      await board.getByRole('button', { name: '結果を確定' }).click()
      if (seat === 1) {
        await expect(other.getByText('勝　' + names[0], { exact: true })).toBeVisible()
        await expect(other.getByRole('columnheader', { name: '賞状' })).toHaveCount(0)
      }
    }
    await expect(other.getByRole('heading', { name: '選手ごとの成績' })).toBeVisible()
    await expect(other.locator('tbody tr').first()).toContainText(names[0])
    await expect(other.locator('tbody tr').first()).toContainText('個人の合計 2勝1敗')
    await fits(other)
    await expect(button(other, 'PDF')).toHaveCount(0)
    await button(other, 'トーナメント表').click()
    await expect(other.locator('main .board')).toHaveCount(3)
    await fits(other)
  })
})

test('online team boards feed standings, support spectating and resolve unstarted forfeits', async ({
  page,
  browser,
}) => {
  test.setTimeout(120_000)
  await clubs(browser, page, async (players, users, names) => {
    const url = await enter(players, users, false)
    await expect(button(page, '全員を受付')).toHaveCount(0)
    for (const p of players) {
      if (p.url() !== url) await p.goto(url)
      await button(p, 'チェックイン').click()
      await expect(button(p, 'チェックイン取消')).toBeVisible()
    }
    await button(page, '大会開始').click()
    const boards = page.locator('main .board')
    await expect(boards).toHaveCount(3)
    await expect(boards.first().getByRole('link', { name: '観戦' })).toHaveCount(0)
    await expect(boards.last().getByRole('link', { name: '観戦' })).toBeVisible()
    const duel = [players[1], players[4]]
    for (const p of duel) {
      await p.locator('main .board').nth(1).getByRole('link', { name: '卓に入る' }).click()
      await expect(p).toHaveURL(/#\/room\//)
      await button(p, '準備完了').click()
    }
    await button(duel[1], '投了する').click()
    await expect(boards.nth(1).getByRole('link', { name: '局後検討' })).toBeVisible()
    for (const seat of [0, 2]) {
      const table = boards.nth(seat)
      await table.getByRole('combobox', { name: '勝者' }).selectOption({ label: users[seat] })
      await table.getByRole('button', { name: '不戦勝を確定' }).click()
    }
    await expect(page.getByRole('heading', { name: '選手ごとの成績' })).toBeVisible()
    for (const name of ['個人の合計勝数', '個人の合計敗数'])
      await expect(page.getByRole('columnheader', { name })).toBeVisible()
    await expect(page.locator('tbody tr').first()).toContainText(names[0])
    await button(page, 'トーナメント表').click()
    await expect(page.getByText('不戦勝', { exact: false })).toHaveCount(2)
    await expect(page.getByRole('link', { name: '局後検討', exact: true })).toHaveCount(1)
  })
})

test('a ten-bot knockout shows six seeds advancing to round two and two first-round games', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await register(page)
  await page.goto('/#/events/new')
  await page.getByLabel('大会名').fill('botトーナメント')
  await select(page, '対戦形式').selectOption('knockout')
  await button(page, '大会を公開').click()
  for (let i = 1; i <= 10; i++) {
    await button(page, 'botを追加').click()
    await expect(button(page, 'botを外す')).toHaveCount(i)
  }
  await button(page, '大会開始').click()
  await expect(page.getByText('シード（第2回戦へ）', { exact: true })).toHaveCount(6)
  await expect(page.locator('main .board')).toHaveCount(2)
  await expect(page.getByText('不戦勝', { exact: true })).toHaveCount(0)
  await fits(page)
})

test('calendar text folds by UTF-8 bytes and escapes arbitrary venue and description lines', () => {
  const longName = '素数大富豪の大会'.repeat(6)
  const value = calendar(
    {
      id: 'abc123',
      start: Date.parse('2026-12-18T00:05:00+09:00'),
      name: longName,
      mode: 'swiss',
      preset: 'standard',
      onsite: true,
      venue: '東館,集会室;第2卓',
      about: 'A\\B\r\nBEGIN:VEVENT\r\nATTENDEE:test',
    },
    'https://example.test',
    Date.parse('2026-12-15T12:11:00Z'),
  )
  for (const line of value.split('\r\n')) expect(Buffer.byteLength(line)).toBeLessThanOrEqual(75)
  const lines = value.replaceAll('\r\n ', '').split('\r\n')
  expect(lines.filter((l) => l === 'BEGIN:VEVENT')).toHaveLength(1)
  expect(lines.some((l) => l.startsWith('ATTENDEE:'))).toBe(false)
  expect(lines).toContain('DTSTART:20261217T150500Z')
  expect(lines).toContain('SUMMARY:' + longName)
  expect(lines).toContain('LOCATION:東館\\,集会室\\;第2卓')
  expect(lines).toContain('URL:https://example.test/#/events/abc123')
  expect(lines.find((l) => l.startsWith('DESCRIPTION:'))).toContain(
    'A\\\\B\\nBEGIN:VEVENT\\nATTENDEE:test',
  )
})

test('an open tournament can be saved to a calendar from a narrow screen', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await register(page)
  await page.goto('/#/events/new')
  await page.getByLabel('大会名').fill('素数の夕べ')
  await select(page, '会場').selectOption({ label: '対面' })
  await page.getByLabel('会場名').fill('和室')
  await button(page, '大会を公開').click()
  const calendarFile = page.waitForEvent('download')
  await button(page, 'カレンダーに保存').click()
  const download = await calendarFile
  expect(download.suggestedFilename()).toMatch(/^qkpp-[a-f0-9]+\.ics$/)
  const contents = await readFile(await download.path(), 'utf8')
  expect(contents).toContain('SUMMARY:素数の夕べ\r\n')
  expect(contents).toContain('LOCATION:和室\r\n')
  expect(contents.replaceAll('\r\n ', '')).toContain('URL:' + page.url())
  await fits(page)
})

test('a cohost edits league rules, adds a bot and sees chat and a series withdrawal', async ({
  page,
  browser,
}) => {
  const other = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    const [, handle] = await Promise.all([register(page), register(other)])
    await page.goto('/#/events/new')
    await page.getByLabel('大会名').fill('春リーグ')
    await select(page, '対戦形式').selectOption('league')
    await button(page, '大会を公開').click()
    await expect(page).toHaveURL(/#\/events\/[a-f0-9]+$/)
    await other.goto(page.url())
    await expect(button(other, '参加登録')).toBeVisible()
    await expect(other.getByLabel('大会へのメッセージ')).toHaveCount(0)
    await page.getByText('共同主催者を管理').click()
    await page.getByLabel('共同主催者を検索').fill(handle)
    await button(page, '共同主催者に追加').click()
    await button(other, '大会の設定を変更').click()
    await other.getByLabel('先取本数').fill('2')
    await button(other, 'ルールを調整').click()
    await other.getByLabel('配札', { exact: true }).fill('6')
    await select(other, '時計').selectOption('fischer')
    await expect(other.getByLabel('レート戦', { exact: true })).toBeDisabled()
    await fits(other)
    await button(other, '設定を保存').click()
    await expect(page.getByText('2本先取')).toBeVisible()
    await button(other, 'botを追加').click()
    await expect(button(page, 'botを外す')).toBeVisible()
    await other.getByLabel('大会へのメッセージ').fill('まもなく開始します')
    await button(other, '送信').click()
    await expect(page.getByRole('log', { name: '大会チャットの履歴' })).toContainText(
      'まもなく開始します',
    )
    await button(page, '参加登録').click()
    await button(page, 'チェックイン').click()
    await button(other, '大会開始').click()
    await expect(button(page, '大会の設定を変更')).toHaveCount(0)
    await expect(button(other, '次の回戦へ')).toHaveCount(0)
    await page.locator('.board').getByRole('link', { name: '卓に入る' }).click()
    await button(page, '準備完了').click()
    await button(page, '投了する').click()
    await page.getByRole('link', { name: '大会に戻る' }).click()
    await expect(page.locator('.board')).toContainText('第2局')
    await expect(page.locator('.board')).toContainText(/0 – 1|1 – 0/)
    await button(page, '途中棄権').click()
    await expect(other.locator('tbody tr').last()).toContainText('棄権')
    await fits(other)
  } finally {
    await other.close()
  }
})

test('a two-win onsite match records each game and counts one match win', async ({
  page,
  browser,
}) => {
  const other = await browser.newPage()
  try {
    const [host, peer] = await Promise.all([register(page), register(other)])
    await page.goto('/#/events/new')
    await page.getByLabel('大会名').fill('二本先取')
    await page.getByLabel('先取本数').fill('2')
    await select(page, '会場').selectOption({ label: '対面' })
    await page.getByLabel('会場名').fill('和室')
    await button(page, '大会を公開').click()
    await expect(page).toHaveURL(/#\/events\/[a-f0-9]+$/)
    await other.goto(page.url())
    for (const p of [page, other]) {
      await button(p, '参加登録').click()
      await button(p, 'チェックイン').click()
    }
    await button(page, '大会開始').click()
    for (const [i, winner] of [host, peer, host].entries()) {
      await expect(button(page, '第' + (i + 1) + '局を登録')).toBeVisible()
      await select(page, '勝者').selectOption({ label: winner })
      await button(page, '第' + (i + 1) + '局を登録').click()
    }
    await expect(page.locator('tbody tr').first()).toContainText(host)
    await expect(page.locator('tbody tr').first().locator('td').nth(2)).toHaveText('1')
  } finally {
    await other.close()
  }
})

test('a five-player league releases a new pairing while the other first-round table stays open', async ({
  page,
  browser,
}) => {
  const guests = await Promise.all(Array.from({ length: 4 }, () => browser.newPage()))
  try {
    const players = [page, ...guests]
    await Promise.all(players.map(register))
    await page.goto('/#/events/new')
    await page.getByLabel('大会名').fill('五人リーグ')
    await select(page, '対戦形式').selectOption('league')
    await select(page, '会場').selectOption({ label: '対面' })
    await page.getByLabel('会場名').fill('和室')
    await button(page, '大会を公開').click()
    await expect(page).toHaveURL(/#\/events\/[a-f0-9]+$/)
    await Promise.all(guests.map((p) => p.goto(page.url())))
    await Promise.all(
      players.map(async (p) => {
        await button(p, '参加登録').click()
        await button(p, 'チェックイン').click()
        await expect(button(p, 'チェックイン取消')).toBeVisible()
      }),
    )
    await expect(page.getByText(/5人チェックイン/)).toBeVisible()
    await button(page, '大会開始').click()
    const boards = page.locator('main .board')
    await expect(boards).toHaveCount(2)
    await boards.first().getByLabel('勝者').selectOption({ index: 1 })
    await boards.first().getByRole('button', { name: '結果を確定' }).click()
    await expect(boards).toHaveCount(3)
    await page.getByLabel('未確定のみ').check()
    await expect(boards).toHaveCount(2)
    await expect(page.getByRole('heading', { name: '第1回戦' })).toBeVisible()
    await expect(page.getByRole('heading', { name: /第[2-5]回戦/ })).toBeVisible()
    await select(page, '表示する回戦').selectOption({ label: '第1回戦' })
    await expect(boards).toHaveCount(1)
    await button(page, '選手を呼び出す').click()
    await expect(page.getByText('この卓の選手を呼び出しました。')).toBeVisible()
    await select(page, '勝者').selectOption({ index: 1 })
    await button(page, '結果を確定').click()
    await expect(boards).toHaveCount(0)
  } finally {
    await Promise.all(guests.map((p) => p.close()))
  }
})
