import { requireFeatures, flags } from './features'
import { expect, test, type Page } from './fixtures'
import AxeBuilder from '@axe-core/playwright'
import { randomUUID } from 'node:crypto'
import {
  beatsField,
  compose,
  draft,
  eventLabel,
  readPlay,
  remapOrder,
  writePlay,
} from '../src/play/draft'
import { drawableCount, preset, type MoveRecord, type View } from '../src/rules/types'
import { handFlow } from '../src/play/flow'
import { arrivals } from '../src/play/arrivals'
import { RuleHistory, settingsKey } from '../src/play/ruleHistory'
import { ruleSheet } from '../src/play/ruleSheet'
import { decisionReader, type Decision } from '../src/play/scan'
import { queueRefresh } from '../src/play/refresh'
import { timeToWarn } from '../src/play/alerts'

function button(page: Page, name: string) {
  return page.getByRole('button', { name, exact: true })
}

test('short rule sheets use the same names as the table and the preset editor', () => {
  const standard = ruleSheet(preset('standard'), true).text
  for (const name of ['グロタンカット', 'ラマヌジャン革命', 'Xの1枚出し'])
    expect(standard).toContain(name)
  const classic = ruleSheet(preset('classic'), true).text
  expect(classic).toContain('スペ3返し')
  expect(classic).toContain('すべての札を配る')
})

test('Drawable cards include only discards that the preset can recycle', () => {
  const piles = { deck: ['?'], discard: ['2s', '3h'] }
  for (const id of ['standard', 'beginner', 'composite', 'semiprime'] as const) {
    const settings = preset(id)
    expect(drawableCount(settings, piles)).toBe(3)
    expect(drawableCount({ ...settings, refill: 'shuffle' }, piles)).toBe(3)
    expect(drawableCount({ ...settings, refill: 'none' }, piles)).toBe(1)
  }
  expect(drawableCount(preset('classic'), { ...piles, deck: [] })).toBe(0)
})

test('Hand counts follow draws, failed declarations and plays after the starting position', () => {
  const play: MoveRecord = {
    seat: 1,
    action: { type: 'play', cards: ['2d'] },
    value: '2',
    text: '2',
    clear: false,
    penalty: false,
    out: false,
    revolution: false,
    drawn: [],
  }
  const recent: MoveRecord[] = [
    { ...play, seat: 0, penalty: true, drawn: ['2d'] },
    play,
    { ...play, seat: 0, action: { type: 'draw' }, drawn: ['2d'] },
  ]
  expect(eventLabel(recent[0])).toBe('誤宣言・1枚引く')
  expect(handFlow(recent, 0, 0, 6, false).counts).toEqual([4, 5, 5, 6])
  expect(handFlow(recent, 1, 0, 6, true).penalty).toBe(0)
  expect(handFlow(recent, 0, 1, 2, false).counts).toEqual([3, 3, 2, 2])
  expect([...arrivals(recent, 0, 0, 6)]).toEqual([
    [5, '引'],
    [4, '罰'],
  ])
  expect([...arrivals(recent, 2, 0, 6)]).toEqual([[5, '引']])
  recent.push({ ...play, seat: 0, action: { type: 'pass' } })
  expect(arrivals(recent, 0, 0, 6).size).toBe(0)
})

test('A burst of room revisions results in one pending refresh', async () => {
  let updates = 0
  let resolve!: () => void
  const first = new Promise<void>((done) => (resolve = done))
  const queue = queueRefresh(async () => {
    if (++updates === 1) await first
  })
  void queue.load()
  await Promise.resolve()
  const requests = Array.from({ length: 125 }, (_, i) => queue.load(i))
  expect(updates).toBe(1)
  resolve()
  await Promise.all(requests)
  expect(updates).toBe(2)
  queue.stop()
  await queue.load(126)
  expect(updates).toBe(2)
})

test('Timer warnings respect the exact deadline and do not repeat', () => {
  expect(timeToWarn(12000, 1999, 10, 0)).toBe(false)
  expect(timeToWarn(12000, 2000, 10, 0)).toBe(true)
  expect(timeToWarn(12000, 2200, 10, 12000)).toBe(false)
  expect(timeToWarn(12000, 12000, 10, 0)).toBe(false)
  expect(timeToWarn(12000, 11000, 0, 0)).toBe(false)
  expect(timeToWarn(null, 2000, 10, 0)).toBe(false)
})

test('Rule drafts combine numeric input, restore the last valid state and drop branched redo', () => {
  const original = preset()
  const versions = new RuleHistory(original)
  const edit = new EventTarget()
  const changed = { ...original, handSize: 1 }
  versions.record(changed, true, edit)
  changed.handSize = 13
  versions.record(changed, true, edit)
  expect(versions.move(-1)).toEqual(original)
  expect(versions.move(1)?.handSize).toBe(13)
  versions.record({ ...changed, handSize: 0 }, false, edit)
  expect(versions.move(-1)?.handSize).toBe(13)
  expect(versions.move(-1)).toEqual(original)
  expect(versions.record(preset('classic'), true, null).redo).toBe(false)
  expect(settingsKey(original)).toBe(
    settingsKey(Object.fromEntries(Object.entries(original).reverse())),
  )
})

async function leave(page: Page) {
  page.once('dialog', (dialog) => dialog.accept())
  await button(page, '投了する').click()
  await expect(page.getByRole('heading', { name: '対局結果', exact: true })).toBeVisible()
}
async function room(page: Page) {
  await page.goto('/#/play')
  await button(page, '部屋を作る').click()
  await button(page, '設定を変更').click()
  const modal = page.getByRole('dialog')
  await modal.getByLabel('先手').selectOption({ index: 1 })
  return modal
}
async function noOverflow(page: Page) {
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth),
  ).toBeLessThanOrEqual(0)
}

// Hold only table reads. Presence, session checks and all other messages
// continue across a real WebSocket to the server.
async function gateTable(page: Page, operation = 'play.room') {
  const replies: (() => void)[] = []
  const pending = new Map<number, string>()
  const gate = {
    hold: false,
    loseChatAck: false,
    actions: 0,
    replies,
    /** Requests of the gated operation still waiting for a reply. */
    inflight: () => [...pending.values()].filter((op) => op === operation).length,
    release() {
      gate.hold = false
      for (const send of replies.splice(0)) send()
    },
  }
  await page.routeWebSocket('**/api/ws', (client) => {
    const server = client.connectToServer()
    client.onMessage((message) => {
      if (typeof message === 'string') {
        const { id, op } = JSON.parse(message)
        pending.set(id, op)
        if (op === 'play.action') gate.actions++
      }
      server.send(message)
    })
    server.onMessage((message) => {
      if (typeof message === 'string') {
        const { id, ok } = JSON.parse(message)
        const op = pending.get(id)
        pending.delete(id)
        if (gate.loseChatAck && op === 'play.chat' && ok) {
          gate.loseChatAck = false
          gate.hold = true
          return Promise.all([client.close(), server.close()])
        }
        if (gate.hold && op === operation) {
          replies.push(() => client.send(message))
          return
        }
      }
      client.send(message)
    })
  })
  return gate
}

test('Waiting-room recovery checks a lost chat acknowledgement before accepting more actions', async ({
  page,
}) => {
  const gate = await gateTable(page)
  await room(page)
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await expect(button(page, '対局開始')).toBeEnabled()
  const input = page.getByLabel('メッセージ', { exact: true })
  await expect(page.getByText('スタンプ', { exact: true })).toHaveCount(0)
  await input.fill('送信直後に切断')
  gate.loseChatAck = true
  await button(page, '送信').click()
  await expect.poll(() => gate.replies.length).toBe(1)
  await expect(page.getByText('待合室を更新しています。')).toBeVisible()
  for (const name of ['対局開始', '設定を変更', 'botを追加', '退室', '送信']) {
    await expect(button(page, name)).toBeDisabled()
  }
  gate.release()
  await expect(button(page, '対局開始')).toBeEnabled()
  await expect(page.getByRole('log').getByText(/送信直後に切断/)).toHaveCount(1)
  await expect(input).toHaveValue('')
  await expect(button(page, '送信')).toBeDisabled()
  await button(page, '退室').click()
})

test('A returning tab ignores a late table reply and checks another tab’s move and resignation', async ({
  page,
}) => {
  const gate = await gateTable(page)
  await startSolo(page)
  const mirror = await page.context().newPage()
  try {
    await mirror.goto(page.url())
    await expect(button(mirror, '1枚引く')).toBeEnabled()
    await page.locator('.card-btn').first().click()
    // Selecting a card previews the form on the server. Let it finish first.
    await expect.poll(() => gate.inflight()).toBe(0)
    gate.hold = true
    await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
    await expect.poll(() => gate.replies.length).toBe(1)
    await button(mirror, '1枚引く').click()
    await expect(button(mirror, '1枚引く')).toBeDisabled()
    await page.evaluate(() =>
      window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })),
    )
    gate.replies.shift()!()
    await expect.poll(() => gate.replies.length).toBe(1)
    await expect(page.getByText('再接続中です。手番と時計を確認しています。')).toBeVisible()
    await expect(button(page, '投了する')).toBeDisabled()
    await expect(page.getByRole('timer')).toHaveCount(0)
    await page.keyboard.press('p')
    gate.release()
    await expect(button(page, '1枚引く')).toBeDisabled()
    expect(gate.actions).toBe(0)
    await expect(page.locator('.card-btn')).toHaveCount(12)
    await expect(page.locator('.card-btn[aria-pressed=true]')).toHaveCount(1)
    await leave(mirror)
    await expect(page.getByRole('heading', { name: '対局結果' })).toBeVisible()
    await expect(page.locator('.card-btn')).toHaveCount(0)
  } finally {
    await mirror.close()
  }
})

test('A penalty in another tab keeps saved hands and cancels a pending selection and touch sorting', async ({
  browser,
}) => {
  const context = await browser.newContext({
    viewport: { width: 360, height: 780 },
    hasTouch: true,
  })
  const page = await context.newPage()
  try {
    const settings = await room(page)
    await button(page, 'ルールを調整').click()
    await settings.getByLabel(/配札/).fill('3')
    await settings.getByLabel(/デッキ数/).fill('1')
    await settings.getByLabel(/1組のジョーカー/).fill('0')
    await settings.getByLabel(/1組の札のリスト/).fill('16*4')
    await button(page, '設定を保存').click()
    await button(page, 'botを追加').click()
    await button(page, '対局開始').click()
    await expect(button(page, '1枚引く')).toBeEnabled()
    const cards = page.locator('.card-btn')
    const saved = page.getByRole('group', { name: '控えた手' })
    await cards.first().tap()
    await button(page, '手を控える').tap()
    await expect(saved).toBeVisible()
    await cards.last().tap()
    const mirror = await context.newPage()
    await mirror.goto(page.url())
    await button(mirror, '1枚引く').click()
    await expect(cards).toHaveCount(4)
    await mirror.locator('.card-btn').first().click()
    await button(mirror, '出す').click()
    await expect(cards).toHaveCount(5)
    // Saved hands survive other moves while their cards stay in the hand.
    await expect(saved).toBeVisible()
    await expect(page.locator('.card-btn[aria-pressed=true]')).toHaveCount(0)
    await expect(button(mirror, 'パス')).toBeEnabled()
    await mirror.locator('.card-btn').first().click()
    await expect(button(mirror, '出す')).toBeEnabled()
    await page.bringToFront()
    await button(page, '並べ替え').tap()
    const cdp = await page.context().newCDPSession(page)
    const point = await cards.first().evaluate((card) => {
      const rect = card.getBoundingClientRect()
      return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 }
    })
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [point] })
    await button(mirror, '出す').press('Enter')
    await expect(cards).toHaveCount(6)
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    await expect(button(page, '並べ替え')).toBeVisible()
    await expect(page.locator('.card-btn[aria-pressed=true]')).toHaveCount(0)
    await noOverflow(page)
    await leave(page)
  } finally {
    await context.close()
  }
})

test('An interrupted replay seek keeps the last confirmed position and cached steps', async ({
  page,
}) => {
  const gate = await gateTable(page, 'play.review')
  await startSolo(page)
  await button(page, '1枚引く').click()
  await expect(button(page, '1枚引く')).toBeDisabled()
  await leave(page)
  await expect(page.getByRole('heading', { name: 'この局で出会った数' })).toHaveCount(0)
  await expect(page.getByText('この対局で出した数はありません。')).toHaveCount(0)
  await expect(page.getByRole('link', { name: 'アカウントを登録' })).toBeVisible()
  await page.getByRole('link', { name: '局後検討' }).click()
  await button(page, '1手進む').click()
  await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/1$/)
  gate.hold = true
  await button(page, '最後へ').click()
  await expect.poll(() => gate.replies.length).toBe(1)
  await page.evaluate(() =>
    window.dispatchEvent(new PageTransitionEvent('pagehide', { persisted: true })),
  )
  gate.hold = false
  const counter = page.getByLabel('手数を指定')
  await expect(counter).toHaveValue('1')
  await expect(button(page, 'そのまま指す')).toBeDisabled()
  await button(page, '最初へ').click()
  await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/0$/)
  await button(page, '最後へ').click()
  await expect(counter).toHaveValue('0')
  await page.evaluate(() =>
    window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })),
  )
  await expect(button(page, 'そのまま指す')).toBeEnabled()
  await button(page, '最後へ').click()
  await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/2$/)
})

test('Two guests can join, chat, reconnect, watch safely and rematch', async ({
  page,
  browser,
}) => {
  const guest = await browser.newPage({ viewport: { width: 360, height: 780 } })
  const stream = await page.context().newPage()
  try {
    await page.bringToFront()
    const settings = await room(page)
    await settings.getByLabel('時計').selectOption('fischer')
    await button(page, '設定を保存').click()
    await expect(settings).toBeHidden()
    await guest.goto(page.url())
    await guest.getByLabel('ゲスト名').fill('テスト対局者')
    await button(guest, '参加する').click()
    await button(guest, '準備完了').waitFor()
    await noOverflow(guest)
    await guest.getByLabel('メッセージ', { exact: true }).fill('よろしくお願いします')
    await button(guest, '送信').click()
    await expect(page.getByRole('log')).toContainText('よろしくお願いします')
    await button(guest, '準備完了').click()
    await button(page, '対局開始').click()
    await expect(page.getByRole('timer')).toBeVisible()
    await button(page, '1枚引く').click()
    await expect(button(page, '1枚引く')).toBeDisabled()
    await expect(guest.getByRole('log', { name: '対局中の数譜' })).toContainText('D(?)')
    await page.reload()
    await expect(button(page, '1枚引く')).toBeDisabled()
    await stream.goto(page.url().replace('/room/', '/overlay/'))
    await expect(stream.getByText('場は空です')).toBeVisible()
    await expect(stream.getByRole('heading', { name: /手札/ })).toHaveCount(0)
    await expect(stream.getByRole('log')).toHaveCount(0)
    await button(page, 'パス').click()
    await expect(button(guest, '1枚引く')).toBeEnabled()
    await noOverflow(guest)
    await leave(guest)
    await button(page, '再戦').click()
    await expect(button(page, '対局開始')).toBeDisabled()
    await button(guest, '再戦の部屋へ').click()
    await button(guest, '準備完了').click()
    await expect(button(page, '対局開始')).toBeEnabled()
    await button(guest, '退室').click()
    await button(page, '退室').click()
  } finally {
    await guest.close()
    await stream.close()
  }
})

test('A delayed waiting-room exit does not turn into a resignation', async ({ page, browser }) => {
  const guest = await browser.newPage()
  try {
    let release: (() => void) | undefined
    await guest.routeWebSocket('**/api/ws', (client) => {
      const server = client.connectToServer()
      client.onMessage((message) => {
        if (!release && typeof message === 'string' && JSON.parse(message).op === 'play.leave') {
          release = () => server.send(message)
        } else {
          server.send(message)
        }
      })
    })
    await room(page)
    await button(page, '設定を保存').click()
    await guest.goto(page.url())
    await button(guest, '参加する').click()
    await button(guest, '準備完了').click()
    await expect(button(page, '対局開始')).toBeEnabled()
    await button(guest, '退室').click()
    await expect.poll(() => !!release).toBe(true)
    await button(page, '対局開始').click()
    await expect(button(page, '1枚引く')).toBeEnabled()
    release!()
    await expect(guest.getByText(/対局が始まったため退室しませんでした/)).toBeVisible()
    await button(page, 'パス').click()
    await expect(button(guest, '1枚引く')).toBeEnabled()
    await leave(guest)
    await expect(page.getByRole('heading', { name: '対局結果' })).toBeVisible()
  } finally {
    await guest.close()
  }
})

test('New audiences cannot see earlier chat or receive stale drafts', async ({ page, browser }) => {
  const guest = await browser.newPage()
  const later = await browser.newPage()
  const mirror = await page.context().newPage()
  try {
    await page.bringToFront()
    const settings = await room(page)
    await button(page, '設定を保存').click()
    await expect(settings).toBeHidden()
    await guest.goto(page.url())
    await button(guest, '参加する').click()
    await expect(button(guest, '準備完了')).toBeVisible()
    await mirror.bringToFront()
    await mirror.goto(page.url())
    await button(mirror, '設定を変更').click()
    const otherDraft = mirror.getByRole('dialog')
    await otherDraft.getByLabel('部屋名').fill('別のタブでの編集中')
    await page.bringToFront()
    await button(page, '設定を変更').click()
    await settings.getByLabel('公開範囲').selectOption('private')
    await expect(settings.getByText(/チャット履歴が消えます/)).toBeVisible()
    await button(page, '設定を保存').click()
    await expect(settings).toBeHidden()
    await expect(otherDraft.getByRole('alert')).toContainText('部屋の設定か席順が変わりました')
    await expect(button(mirror, '設定を保存')).toBeDisabled()
    await mirror.bringToFront()
    await button(mirror, '入力を破棄して読み直す').click()
    await expect(otherDraft.getByLabel('公開範囲')).toHaveValue('private')
    await expect(otherDraft.getByLabel('部屋名')).toHaveValue('')
    await expect(button(mirror, '設定を保存')).toBeEnabled()
    await button(mirror, '閉じる').click()
    await page.bringToFront()
    const input = guest.getByLabel('メッセージ', { exact: true })
    await expect(guest.getByText('招待制', { exact: true })).toBeVisible()
    await input.fill('招待された人だけの会話')
    await button(guest, '送信').click()
    await expect(page.getByRole('log')).toContainText('招待された人だけの会話')
    await expect(input).toHaveValue('')
    await input.fill('招待された人だけへの下書き')
    await button(page, '設定を変更').click()
    await settings.getByLabel('公開範囲').selectOption('public')
    await button(page, '設定を保存').click()
    await expect(settings).toBeHidden()
    await expect(input).toHaveValue('')
    await expect(guest.getByRole('log')).not.toContainText('招待された人だけ')
    await later.goto(page.url())
    await button(later, '参加する').click()
    await expect(later.getByRole('log')).toContainText('メッセージは参加者にだけ届きます')
  } finally {
    await guest.close()
    await later.close()
    await mirror.close()
  }
})

test('The current play, declarations, seats and revolution stay visible across turns', async ({
  page,
  browser,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({
        accent: '#ffeeaa',
        tertiary: '#331100',
      }),
    ),
  )
  const config = await room(page)
  await config.getByLabel('時計').selectOption('fischer')
  await button(page, 'ルールを調整').click()
  await config.getByLabel(/配札/).fill('7')
  await config.getByLabel(/1組の札のリスト/).fill('14*X')
  await button(page, '設定を保存').click()
  const other = await browser.newPage({ viewport: { width: 360, height: 780 } })
  async function playJokers(player: Page, values: string[]) {
    await expect(button(player, 'パス')).toBeEnabled()
    await player.keyboard.type('x'.repeat(values.length))
    const declarations = player.locator('select.declaration')
    await expect(declarations).toHaveCount(values.length)
    for (const [i, label] of values.entries()) await declarations.nth(i).selectOption({ label })
    await button(player, '出す').click()
  }
  try {
    await other.goto(page.url())
    await other.getByLabel('ゲスト名').fill('対局相手')
    await button(other, '参加する').click()
    await button(other, '準備完了').click()
    await button(page, '対局開始').click()
    const field = page.getByRole('region', { name: '場', exact: true })
    const seats = page.getByRole('region', { name: '対局者' })
    await expect(field).toHaveCSS('background-color', 'rgb(255, 238, 170)')
    await expect(field.getByRole('timer')).toBeVisible()
    await expect(seats.locator('[aria-current]')).toContainText('自分')
    await playJokers(page, ['1', '7', '2', '9'])
    await expect(field).toHaveCSS('background-color', 'rgb(14, 71, 33)')
    await expect(field).toHaveCSS('color', 'rgb(255, 255, 255)')
    const revolution = field.getByText('革命中', { exact: true })
    await expect(revolution).toHaveCSS('background-color', 'rgb(51, 17, 0)')
    await expect(revolution).toHaveCSS('color', 'rgb(255, 255, 255)')
    const otherField = other.getByRole('region', { name: '場', exact: true })
    await expect(otherField).toHaveCSS('background-color', 'rgb(14, 71, 33)')
    const otherRevolution = otherField.getByText('革命中', { exact: true })
    await expect(otherRevolution).toHaveCSS('background-color', 'rgb(255, 127, 39)')
    await expect(otherRevolution).toHaveCSS('color', 'rgb(0, 0, 0)')
    await expect(field).toContainText('4枚で、これより小さい数')
    await expect(field.getByText('1729')).toBeVisible()
    await expect(field.getByRole('img', { name: 'ジョーカーを7として宣言' })).toContainText('X→7')
    await expect(seats.locator('[aria-current]')).toContainText('対局相手')
    await expect(seats.getByRole('listitem').first()).toContainText('3枚')
    await expect(seats.getByRole('listitem').last()).toContainText('7枚')
    await expect(seats.getByRole('img')).toHaveCount(0)
    await noOverflow(other)
    await playJokers(other, ['1', '0', '0', '9'])
    await expect(field.getByText('1009')).toBeVisible()
    await expect(field.getByRole('img')).toHaveCount(4)
    await expect(field.getByRole('img', { name: 'ジョーカーを0として宣言' })).toHaveCount(2)
    await expect(field).toContainText('対局相手の札')
    await expect(field).toContainText('引ける枚数 0枚')
    await expect(button(page, '1枚引く')).toBeDisabled()
    const history = page.locator('details').filter({ hasText: '場の履歴' })
    await expect(history).toHaveJSProperty('open', false)
    await history.locator('summary').press('Enter')
    await expect(
      page
        .getByRole('complementary', { name: '対局情報' })
        .getByRole('img', { name: 'ジョーカーを7として宣言' }),
    ).toBeVisible()
    for (const width of [1280, 768, 767, 360]) {
      await page.setViewportSize({ width, height: 720 })
      await noOverflow(page)
      const felt = (await field.boundingBox())!
      const people = (await seats.boundingBox())!
      if (width >= 768) expect(people.x).toBeGreaterThan(felt.x + felt.width)
      else expect(people.y + people.height).toBeLessThanOrEqual(felt.y)
      await expect(button(page, '出す')).toBeInViewport()
    }
    await button(page, 'パス').click()
    await expect(field).toContainText('場は空です')
    await expect(field).toContainText('革命中')
    await expect(field).toContainText('山札 0枚')
    await expect(field).toContainText('引ける枚数 8枚')
    await button(other, '1枚引く').click()
    await expect(field).toContainText('山札 7枚')
    await expect(field).toContainText('引ける枚数 7枚')
    await expect(page.getByText(/場の履歴/)).toHaveCount(0)
    await leave(page)
  } finally {
    await other.close()
  }
})

test('V assigns the selected X before the preview returns and keeps later input playable', async ({
  page,
}) => {
  const gate = await gateTable(page)
  const config = await room(page)
  await button(page, 'ルールを調整').click()
  await config.getByLabel(/配札/).fill('5')
  await config.getByLabel(/1組の札のリスト/).fill('10*X')
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await button(page, '対局開始').click()
  await expect(button(page, 'パス')).toBeEnabled()
  const main = page.getByRole('button', { name: /^出す札/ })
  const values = page.locator('select.declaration')
  gate.hold = true
  await page.keyboard.type('xv4')
  await expect(main).toHaveAccessibleName(/出す札 1枚\s*4$/)
  await expect(values).toHaveValue('4')
  await expect(page.locator('.card-btn[aria-pressed=true]')).toHaveCount(1)
  await page.keyboard.type('xv0')
  await expect(main).toHaveAccessibleName(/出す札 2枚\s*40$/)
  await page.keyboard.press('Control+z')
  await expect(values.last()).toHaveValue('')
  await page.keyboard.type('v')
  await page.keyboard.press('Escape')
  await expect(values).toHaveCount(2)
  await page.keyboard.type('vk')
  await expect(values.last()).toHaveValue('13')
  gate.release()
  await expect(button(page, '出す')).toBeEnabled()
  await page.keyboard.press('Escape')
  await page.keyboard.type('xv0')
  await expect(values).toHaveValue('')
  await page.keyboard.type('4')
  await expect(values).toHaveValue('4')
  await page.keyboard.press('Enter')
  const log = page.getByRole('log', { name: '対局中の数譜' })
  await expect(log).toContainText(':X')
  await expect(log).not.toContainText('|X=')
  await expect(page.locator('.card-btn')).toHaveCount(4)
  await page.keyboard.type('xv4=xv2^xv2')
  await page.keyboard.press('Enter')
  await expect(log).toContainText('X=X^X|X=4|X=2|X=2')
  await expect(page.getByText(/捨て札/)).toHaveCount(0)
  await leave(page)
})

test('Exponent towers can be entered by key or by selecting each level and played out', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({
        theme: 'dark',
        textSize: 140,
        cardSize: 140,
        highContrast: true,
      }),
    ),
  )
  await page.goto('/#/learn/editor')
  await page.getByLabel('自分の手札').fill('256223')
  await page.getByLabel('CPUの手札').fill('K')
  await button(page, 'この局面から指す').click()
  await expect(button(page, 'パス')).toBeEnabled()
  await page.keyboard.type('256=2^2^3')
  const preview = page.getByRole('group', { name: '選んだ札' }).locator('strong')
  await expect(preview.locator('sup sup')).toHaveText('3')
  await expect(button(page, '出す')).toBeEnabled()
  await page.keyboard.press('Control+z')
  await expect(preview.locator('sup')).toHaveText('2')
  await page.getByRole('button', { name: /^指数（2段目）/ }).click()
  await page.locator('.card-btn[data-rank="3"]').click()
  await expect(preview.locator('sup sup')).toHaveText('3')
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    await noOverflow(page)
    await expect(page.getByRole('button', { name: /^指数（2段目）.*3$/ })).toBeVisible()
  }
  await button(page, '出す').click()
  await expect(page.getByRole('heading', { name: '勝者の上がり' })).toBeVisible()
  const article = page.getByRole('article').filter({ hasText: '勝者の上がり' })
  await expect(article.getByRole('img')).toHaveCount(6)
  await expect(article.locator('sup sup')).toHaveText('3')
})

test('Factor inputs show a live power and product and keep declarations through undo', async ({
  page,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({
        theme: 'dark',
        textSize: 140,
        cardSize: 140,
        notation: 'numbers',
        highContrast: true,
      }),
    ),
  )
  const config = await room(page)
  await button(page, 'ルールを調整').click()
  await config.getByLabel(/配札/).fill('4')
  await config.getByLabel(/1組の札のリスト/).fill('8*X')
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await button(page, '対局開始').click()
  await expect(button(page, 'パス')).toBeEnabled()
  await page.keyboard.type('x=x^x*x')
  const equation = page.getByRole('group', { name: '出す札と因数分解' })
  const declarations = page.locator('select.declaration')
  await expect(declarations).toHaveCount(4)
  await expect(button(page, '出す')).toBeDisabled()
  for (const [part, label] of [
    ['出す札', '12'],
    ['因数1の底', '2'],
    ['因数1の指数', '2'],
    ['因数2の底', '3'],
  ])
    await page.getByRole('combobox', { name: part + 'の1枚目の宣言' }).selectOption({ label })
  const preview = page.getByRole('group', { name: '選んだ札' }).locator('strong')
  await expect(preview.locator('sup')).toHaveText('2')
  await expect(preview).toContainText(/12\s*=\s*2\s*2\s*×\s*3/)
  await expect(equation.getByRole('button', { name: /^指数.*1枚\s+2$/ })).toBeVisible()
  await expect(equation.getByRole('button', { name: /出す札.*12/ })).toBeVisible()
  await button(page, '最後の行を削除').click()
  await expect(declarations).toHaveCount(3)
  await button(page, '選択を戻す').click()
  await expect(declarations.nth(3)).toHaveValue('3')
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    await noOverflow(page)
    await expect(equation).toBeVisible()
    const overflow = await page
      .locator('.compose, .compose .scroll, .compose .pick')
      .evaluateAll((elements) =>
        elements
          .filter((el) => el.scrollWidth > el.clientWidth || el.scrollHeight > el.clientHeight)
          .map((el) => el.className),
      )
    expect(overflow).toEqual([])
    if (width === 360 || width === 768 || width === 1280) {
      const audit = await new AxeBuilder({ page })
        .include('.board')
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'])
        .analyze()
      expect(audit.violations).toEqual([])
    }
  }
  await button(page, '出す').click()
  await expect(page.getByRole('heading', { name: '対局結果' })).toBeVisible()
  await expect(page.getByRole('heading', { name: '勝者の上がり' })).toBeVisible()
})

test('the third solo joker disqualifies its player even when it empties the hand', async ({
  page,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({ theme: 'dark', textSize: 140, cardSize: 140, highContrast: true }),
    ),
  )
  const config = await room(page)
  await button(page, 'ルールを調整').click()
  await config.getByLabel(/配札/).fill('3')
  await config.getByLabel(/1組の札のリスト/).fill('6*X')
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await button(page, '対局開始').click()
  const cards = page.getByRole('button', { name: 'ジョーカー', pressed: false })
  const warning = page.getByText('次もXの1枚出しで失格')
  for (const count of [3, 2]) {
    await expect(page.getByRole('heading', { name: '手札 ' + count + '枚' })).toBeVisible()
    await expect(cards).toHaveCount(count)
    await expect(warning).toHaveCount(0)
    await expect(button(page, 'パス')).toBeEnabled()
    await cards.first().click()
    await button(page, '出す').click()
    await expect(page.getByText('Xの1枚出しの連続回数 ' + (4 - count))).toBeVisible()
  }
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    await expect(warning).toBeVisible()
    await noOverflow(page)
  }
  await expect(button(page, 'パス')).toBeEnabled()
  await page.keyboard.press('x')
  await button(page, '出す').click()
  await expect(page.getByRole('heading', { name: '対局結果' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'この局で出会った数' })).toHaveCount(0)
  await expect(page.getByRole('row').filter({ hasText: '自分' })).toContainText('2位')
  await expect(page.getByRole('row').filter({ hasText: '自分' })).toContainText(
    'Xの1枚出しが3回続いたため失格',
  )
  await expect(page.getByRole('heading', { name: '勝者の上がり' })).toHaveCount(0)
})

test('Jokers can form a complete factorization, replay and share the result', async ({ page }) => {
  const config = await room(page)
  await button(page, 'ルールを調整').click()
  await config.getByLabel(/配札/).fill('3')
  await config.getByLabel(/1組の札のリスト/).fill('6*X')
  await button(page, '設定を保存').click()
  await expect(config).toBeHidden()
  await button(page, 'botを追加').click()
  await button(page, '対局開始').click()
  const cards = page.getByRole('button', { name: 'ジョーカー', pressed: false })
  await expect(cards).toHaveCount(3)
  // The hand can render before the start request unlocks the board.
  await expect(button(page, '因数を追加')).toBeEnabled()
  await cards.first().click()
  await expect(cards).toHaveCount(2)
  await button(page, '因数を追加').click()
  await button(page, '因数を追加').click()
  const bases = page.getByRole('button', { name: /^底/ })
  for (const i of [0, 1]) {
    await bases.nth(i).click()
    await cards.first().click()
  }
  const declarations = page.getByLabel('宣言')
  await expect(declarations).toHaveCount(3)
  for (const [i, value] of ['6', '2', '3'].entries())
    await declarations.nth(i).selectOption({ label: value })
  await button(page, '出す').click()
  await expect(page.getByRole('heading', { name: '対局結果' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'この局で出会った数' })).toBeVisible()
  const score = page.waitForEvent('download')
  await button(page, '数譜を保存').click()
  const download = await score
  const chunks = []
  for await (const chunk of await download.createReadStream()) chunks.push(chunk)
  expect(Buffer.concat(chunks).toString()).toContain('X=X*X|X=6|X=2|X=3#')
  await expect(page.getByRole('heading', { name: '勝者の上がり' })).toBeVisible()
  await expect(page.getByRole('link', { name: '1手目を検討' })).toHaveAttribute(
    'href',
    /\/replay\/[a-f0-9]+\/0$/,
  )
  await expect(page.getByRole('article').getByRole('img', { name: 'ジョーカー' })).toHaveCount(3)
  await page.getByLabel('結果画像で名前を伏せる').check()
  await page.evaluate(() => {
    const draw = CanvasRenderingContext2D.prototype.fillText
    CanvasRenderingContext2D.prototype.fillText = function (value, x, y, width) {
      if (this.canvas.width === 1200) {
        sessionStorage.setItem('imageText', (sessionStorage.getItem('imageText') || '') + value)
      }
      return draw.call(this, value, x, y, width)
    }
  })
  const image = page.waitForEvent('download')
  await button(page, '結果画像を保存').click()
  const file = await image
  expect(file.suggestedFilename()).toMatch(/\.png$/)
  const data = []
  for await (const chunk of await file.createReadStream()) data.push(chunk)
  const png = Buffer.concat(data)
  expect(png.readUInt32BE(16)).toBe(1200)
  expect(png.readUInt32BE(20)).toBe(630)
  const text = await page.evaluate(() => sessionStorage.getItem('imageText'))
  expect(text).toContain('対局者1')
  expect(text).toContain('6 = 2 × 3')
  expect(text).not.toContain('ゲスト')
  await page.setViewportSize({ width: 360, height: 780 })
  await button(page, '画像を編集').click()
  const editor = page.getByRole('dialog', { name: '結果画像を編集' })
  const preview = editor.getByRole('img', { name: '結果画像のプレビュー' })
  await expect(preview).toHaveAttribute('src', /^blob:/)
  const withHand = await preview.getAttribute('src')
  await page.evaluate(() => sessionStorage.removeItem('imageText'))
  await editor.getByRole('combobox', { name: '画像に載せる手' }).selectOption('-1')
  await expect(preview).toHaveAttribute('src', /^blob:/)
  await expect(preview).not.toHaveAttribute('src', withHand!)
  const ranking = await page.evaluate(() => sessionStorage.getItem('imageText'))
  expect(ranking).toContain('対局者1')
  expect(ranking).not.toContain('6 = 2 × 3')
  await editor.getByRole('button', { name: '次の手を載せる' }).click()
  await expect(editor.getByRole('link', { name: 'この画像を保存' })).toHaveAttribute(
    'download',
    'qk-result.png',
  )
  await noOverflow(page)
  await editor.getByRole('button', { name: '閉じる' }).click()
  await page.getByRole('link', { name: '局後検討' }).click()
  await button(page, '最後へ').click()
  await expect(button(page, '1手進む')).toBeDisabled()
  await page.setViewportSize({ width: 360, height: 780 })
  await button(page, '1手目の札を見る').click()
  const moves = page.getByRole('log', { name: '局後検討の数譜' })
  await expect(moves.getByRole('img', { name: 'ジョーカー' })).toHaveCount(3)
  await expect(moves).toContainText('X=X*X|X=6|X=2|X=3')
  await noOverflow(page)
  await button(page, '1手戻る').click()
  await expect(button(page, '1手進む')).toBeEnabled()
  await expect(page.getByText('本譜の手で練習')).toHaveCount(0)
  await noOverflow(page)
})

test('Official bot choices follow the preset and match the seated bot rating', async ({ page }) => {
  await page.addInitScript(() =>
    localStorage.setItem('qk.v1.prefs', JSON.stringify({ botPreset: 'classic' })),
  )
  await page.goto('/')
  const pick = page.getByLabel('対局するbot')
  const normal = pick.locator('option[value=normal]')
  await expect(normal).toHaveText('中級bot（1600）')

  const config = await room(page)
  await config.getByLabel('公式プリセット').selectOption('composite')
  await button(page, '設定を保存').click()
  await expect(normal).toHaveText('中級bot（1550）')
  await pick.selectOption('normal')
  await button(page, 'botを追加').press('Enter')
  const seat = page.getByRole('listitem').filter({ hasText: '中級bot 1' })
  await expect(seat).toContainText('レート 1550')
  await button(page, '中級bot 1を交代').click()
  const replacement = page.getByLabel('中級bot 1の交代相手')
  await expect(replacement.locator('option[value=expert]')).toHaveText('達人bot（1675）')
  await button(page, '取消').click()

  await button(page, '設定を変更').click()
  await config.getByLabel('公式プリセット').selectOption('standard')
  await button(page, '設定を保存').click()
  await expect(normal).toHaveText('中級bot（1575）')
  await expect(pick).toHaveValue('normal')
  await expect(seat).toContainText('レート 1575')
})

test('A bot acts after a pass and the hand remains playable', async ({ page }) => {
  await page.goto('/#/play')
  await expect(page.getByText('公開・1手60秒・非レート')).toBeVisible()
  await button(page, '入門（1425）のbotと対局').click()
  await expect(page.getByText(/第1局.*非レート.*1手1分/)).toBeVisible()
  await expect(page.getByRole('timer')).toBeVisible()
  await button(page, 'パス').click()
  await expect(button(page, 'パス')).toBeEnabled({ timeout: 15000 })
  await expect(page.getByRole('log', { name: '対局中の数譜' })).toContainText('bot')
  await leave(page)
})

test('A player can save a finished table and relaunch only the reviewed bot lineup', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 780 })
  const config = await room(page)
  await config.getByLabel('公開範囲').selectOption('private')
  await config.getByLabel('部屋名', { exact: true }).fill('ルール練習卓')
  await button(page, '30秒').click()
  const presets = config.getByLabel('公式プリセット')
  await presets.selectOption('classic')
  await button(page, 'ルールを1つ戻す').click()
  await expect(presets).toHaveValue('standard')
  await button(page, 'ルールの変更をやり直す').click()
  await expect(presets).toHaveValue('classic')
  await button(page, 'ルールを1つ戻す').click()
  await expect(config.getByLabel('持ち時間（秒）')).toHaveValue('30')
  await expect(config.getByLabel('部屋名', { exact: true })).toHaveValue('ルール練習卓')
  await noOverflow(page)
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await button(page, '対局開始').click()
  const first = page.url()
  await leave(page)
  await page.getByText('部屋テンプレートに保存').click()
  const name = page.getByLabel('テンプレート名')
  await expect(name).toHaveValue(/初級bot/)
  await name.fill('練習用')
  await button(page, '保存').click()
  await page.getByRole('link', { name: '部屋テンプレートを見る' }).click()
  await expect(page).toHaveURL(/#\/play\/templates$/)
  await page.getByRole('link', { name: '対局ロビーへ' }).click()
  await expect(button(page, '入門（1425）のbotと対局')).toBeEnabled()
  await expect(page.getByText('練習用', { exact: true })).toHaveCount(0)
  await page.getByRole('link', { name: '部屋テンプレート', exact: true }).click()
  await expect(page.getByText('練習用', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: /練習用のテンプレートを確認/ }).click()
  await button(page, 'このルールで遊ぶ').click()
  const imported = page.getByRole('region', { name: '作成したルールで対局' })
  await imported.getByRole('button', { name: 'botと対局', exact: true }).click()
  await expect(imported).toContainText('公開・1手60秒・非レート')
  await noOverflow(page)
  await page.getByRole('link', { name: '部屋テンプレート', exact: true }).click()
  await noOverflow(page)
  await button(page, 'botとすぐ対局').click()
  await expect(page.getByText(/第1局.*非レート.*1手30秒/)).toBeVisible()
  await expect(button(page, '1枚引く')).toBeEnabled()
  await expect(page).not.toHaveURL(first)
  await expect(page.getByText(/初級bot 1/).first()).toBeVisible()
  await leave(page)
  await expect(page.getByRole('link', { name: '第1局の結果' })).toHaveCount(0)
})

test('A private challenge link opens the chosen turn and resumes without a second draw', async ({
  page,
  browser,
}) => {
  await page.addInitScript(() =>
    Object.defineProperty(navigator, 'clipboard', {
      value: {
        writeText: async (value: string) => sessionStorage.setItem('copied', value),
      },
    }),
  )
  const settings = await room(page)
  await settings.getByLabel('公開範囲').selectOption('private')
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await button(page, '対局開始').click()
  await button(page, '1枚引く').click()
  await expect(button(page, '1枚引く')).toBeDisabled()
  await leave(page)
  await expect(page.getByLabel('結果画像で名前を伏せる')).toBeChecked()
  await page.getByRole('link', { name: '局後検討' }).click()
  const step = page.getByLabel('手数を指定')
  await step.fill('1')
  await step.press('Tab')
  await page.getByLabel('次の手を隠して考える').check()
  await button(page, '出題リンクをコピー').click()
  const url = await page.evaluate(() => sessionStorage.getItem('copied'))
  expect(url).toMatch(/\/replay\/[a-f0-9]+\/1\/hand\/[a-f0-9]+$/)
  const guest = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    await guest.goto(url!)
    await expect(guest.getByLabel('手数を指定')).toHaveValue('1')
    await expect(guest.getByLabel('次の手を隠して考える')).toBeChecked()
    await expect(guest.getByRole('heading', { name: '手番の人の手札' })).toBeVisible()
    await expect(guest.getByRole('log')).toHaveCount(0)
    await noOverflow(guest)
    await button(guest, 'そのまま指す').click()
    await expect(button(guest, '1枚引く')).toBeDisabled()
    await expect(guest.locator('.card-btn')).toHaveCount(12)
    await expect(guest.getByRole('group', { name: /公開手札/ })).toHaveCount(0)
    await expect(guest.getByText('1手後から指し直し')).toBeVisible()
    await noOverflow(guest)
    await guest.reload()
    await expect(button(guest, '1枚引く')).toBeDisabled()
    await leave(guest)
    await guest.getByRole('link', { name: '局後検討' }).click()
    await expect(guest.getByLabel('手数を指定')).toHaveValue('1')
    await expect(guest.getByText('ここから指し直し')).toBeVisible()
    await expect(step).toHaveValue('1')
  } finally {
    await guest.close()
  }
})

async function registerPlayer(page: Page) {
  const handle = 'botgame' + randomUUID().replaceAll('-', '').slice(0, 8)
  await page.goto('/#/user/register')
  await page.getByLabel('表示名', { exact: true }).fill(handle)
  await page.getByLabel('ユーザーID', { exact: true }).fill(handle)
  await page.getByLabel('メールアドレス', { exact: true }).fill(handle + '@example.invalid')
  await page.getByLabel('パスワード', { exact: true }).fill(randomUUID())
  await button(page, '登録する').click()
  await expect(page).toHaveURL(/#\/user$/)
}

test('Signed-in players start rated official bot games from home, lobby and learning', async ({
  page,
}) => {
  await registerPlayer(page)
  for (const path of ['', 'play', ...(flags.learn ? ['learn/solo'] : [])]) {
    await page.goto('/#/' + path)
    const start = button(page, path === 'play' ? '入門（1425）のbotと対局' : '対局開始')
    if (path === 'learn/solo')
      await expect(page.getByLabel('相手の強さ').locator('option[value="3"]')).toHaveText(
        '中級（1575）',
      )
    await expect(start).toBeEnabled()
    await expect(page.getByText('公開・1手60秒・レート戦')).toBeVisible()
    await start.press('Enter')
    await expect(page.getByText('レート戦', { exact: true })).toBeVisible()
    await expect(page.getByText(/第1局.*1手1分/)).toBeVisible()
    await expect(page.getByRole('timer')).toBeVisible()
    await leave(page)
  }
})

test('A rated game identifies the bot in the waiting room, on the table, and at the finish', async ({
  page,
}) => {
  await registerPlayer(page)
  const settings = await room(page)
  await expect(settings.getByLabel('レート戦')).toBeChecked()
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  const label = page.getByText('bot', { exact: true })
  await expect(label).toBeVisible()
  await button(page, '対局開始').click()
  await expect(page.getByRole('button', { name: 'パス', exact: true })).toBeEnabled()
  await expect(label).toBeVisible()
  await leave(page)
  await expect(label).toBeVisible()
})

test('An untimed rated bot game explains the deadline and blocks a second deal', async ({
  page,
}) => {
  await registerPlayer(page)
  await page.setViewportSize({ width: 360, height: 780 })
  const settings = await room(page)
  await settings.getByLabel('時計').selectOption('none')
  await expect(settings.getByText(/24時間以内/)).toBeVisible()
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await expect(page.getByText(/24時間以内/)).toBeVisible()
  await button(page, '対局開始').click()
  await expect(page.getByRole('timer')).toBeVisible()
  await expect(page.getByText(/24時間以内/)).toBeVisible()
  await noOverflow(page)
  await page.getByRole('link', { name: 'ロビーへ', exact: true }).click()
  await button(page, '入門（1425）のbotと対局').click()
  await expect(page.getByText(/進行中のbotとのレート戦/)).toBeVisible()
  await page.getByRole('button', { name: /^参加・招待/ }).click()
  await expect(page.getByText('1手24時間で投了')).toBeVisible()
})

test('Personal chat, drag, timer, vibration and replay preferences survive reload', async ({
  page,
  browser,
}) => {
  await page.addInitScript(() => {
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({
        hideChat: true,
        dragSort: false,
        countdown: 30,
        liveClock: false,
        vibrate: true,
        replayMs: 750,
      }),
    )
    Object.defineProperty(navigator, 'vibrate', {
      value: () => {
        sessionStorage.setItem(
          'pulseCount',
          String(Number(sessionStorage.getItem('pulseCount')) + 1),
        )
        return true
      },
    })
  })
  const pulses = () => page.evaluate(() => Number(sessionStorage.getItem('pulseCount')))
  const settings = await room(page)
  await settings.getByLabel('持ち時間（秒）').fill('30')
  await button(page, 'ルールを調整').click()
  await settings.getByLabel(/配札/).fill('1')
  await settings.getByLabel(/1組のジョーカー/).fill('0')
  await settings.getByLabel(/1組の札のリスト/).fill('4*4')
  await button(page, '設定を保存').click()
  await expect(settings).toBeHidden()
  await expect(page.getByRole('log', { name: 'チャットの履歴' })).toHaveCount(0)
  await button(page, '表示').click()
  await expect(page.getByRole('log', { name: 'チャットの履歴' })).toBeVisible()
  const other = await browser.newPage()
  try {
    await other.goto(page.url())
    await button(other, '参加する').click()
    await button(other, '準備完了').click()
    await button(page, '対局開始').click()
    await expect.poll(pulses).toBe(1)
    await expect(page.getByRole('timer')).toHaveCount(0)
    await expect(page.locator('.card-btn')).toHaveAttribute('draggable', 'false')
    await button(page, '1枚引く').click()
    await expect(button(page, '1枚引く')).toBeDisabled()
    await page.reload()
    await expect(button(page, '1枚引く')).toBeDisabled()
    await expect(page.getByRole('log', { name: 'チャットの履歴' })).toBeVisible()
    expect(await pulses()).toBe(1)
    await leave(page)
    await page.getByRole('link', { name: '局後検討' }).click()
    await expect(page.getByLabel('1手の再生時間')).toHaveValue('750')
  } finally {
    await other.close()
  }
})

test('A full lobby table offers live watching instead of an invalid join', async ({
  page,
  browser,
}) => {
  const settings = await room(page)
  const title = '満席確認卓' + Date.now()
  await settings.getByLabel('部屋名').fill(title)
  await settings.getByLabel('定員').selectOption('2')
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await expect(button(page, '対局開始')).toBeEnabled()
  const other = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    await other.goto('/#/play')
    const table = other.locator('article').filter({ hasText: title })
    await expect(table.getByText('満席', { exact: true })).toBeVisible()
    await expect(table.getByRole('button', { name: '参加' })).toHaveCount(0)
    const onlyAvailable = other.getByLabel(/今すぐ参加できる部屋だけ/)
    await onlyAvailable.check()
    await expect(table).toHaveCount(0)
    await onlyAvailable.uncheck()
    await table.getByRole('button', { name: '観戦' }).click()
    await expect(other.getByText('現在は満席です。')).toBeVisible()
    const seat = page.getByRole('link', { name: '自分の席に戻る' })
    await page.goto(other.url())
    await seat.click()
    await button(page, '対局開始').click()
    await expect(other.getByRole('heading', { name: /観戦 ・/ })).toBeVisible()
    await noOverflow(other)
    await page.goto(other.url())
    await expect(seat).toBeVisible()
    await expect(button(page, '1枚引く')).toHaveCount(0)
    await seat.click()
    await leave(page)
    await button(page, '設定を変えて再戦').click()
    await other.getByRole('link', { name: '再戦を観戦' }).click()
    await expect(other.getByText('現在は満席です。')).toBeVisible()
    await expect(other.getByText('第2局')).toBeVisible()
    await expect(other.getByRole('link', { name: '第1局の結果（別タブ）' })).toHaveAttribute(
      'href',
      /#\/watch\//,
    )
    await page.setViewportSize({ width: 360, height: 780 })
    await expect(other.getByText('第2局')).toBeVisible()
    await expect(other.getByText('通算1勝')).toBeVisible()
    await page.getByText(/^先手を選ぶ/).click()
    await button(page, '前局の1位').click()
    await noOverflow(page)
    await button(page, '先手を変更').click()
    await expect(other.getByRole('listitem').filter({ hasText: '初級bot 1' })).toContainText('先手')
    await button(page, '初級bot 1を交代').click()
    await page.getByLabel('初級bot 1の交代相手').selectOption({ label: '中級bot（1575）' })
    await noOverflow(page)
    await button(page, '変更する').click()
    await expect(other.getByRole('listitem').filter({ hasText: '中級bot 1' })).toContainText('先手')
    await expect(other.getByText('第2局')).toHaveCount(0)
    await expect(other.getByText('通算1勝')).toHaveCount(0)
    await expect(other.getByRole('link', { name: '第1局の結果（別タブ）' })).toHaveCount(0)
    await button(page, '退室').click()
  } finally {
    await other.close()
  }
})

test('An explicitly open table can hide both hands and names on a prepared stream', async ({
  page,
  browser,
}) => {
  const config = await room(page)
  await config.getByLabel('公開範囲').selectOption('private')
  await button(page, 'ルールを調整').click()
  await config.getByLabel('手札公開（オープン戦）').check()
  await config.getByLabel(/1組の札のリスト/).fill('23*X')
  await button(page, '設定を保存').click()
  await expect(config).toBeHidden()
  await expect(page.getByText(/対局中は全員の手札/)).toBeVisible()
  await page.getByText('観戦・配信リンク').click()
  const stream = page.getByRole('link', { name: '配信用画面を開く' })
  const original = new URL((await stream.getAttribute('href'))!, page.url()).href
  await page.getByLabel('名前とアイコンを伏せる').check()
  await page.getByLabel('公開された手札を隠す').check()
  await page.getByLabel('配信に載せる数譜').selectOption('3')
  const masked = new URL((await stream.getAttribute('href'))!, page.url()).href
  expect(masked).toBe(original + '/~nh3')
  await button(page, 'botを追加').click()
  const overlay = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    await overlay.goto(masked)
    await expect(overlay.getByText('開始待ち')).toBeVisible()
    await button(page, '対局開始').click()
    await expect(
      page.locator('span.tag').filter({ hasText: '手札公開（オープン戦）' }),
    ).toBeVisible()
    await expect(page.getByRole('group', { name: /の公開手札/ })).toHaveCount(1)
    await page.getByText('観戦・配信リンク').click()
    await expect(page.getByLabel('名前とアイコンを伏せる')).toBeChecked()
    await expect(page.getByLabel('公開された手札を隠す')).toBeChecked()
    await expect(page.getByLabel('配信に載せる数譜')).toHaveValue('3')
    expect(new URL((await stream.getAttribute('href'))!, page.url()).href).toBe(masked)
    await expect(overlay.getByText('席1の手番')).toBeVisible()
    await expect(overlay.getByRole('group', { name: /の公開手札/ })).toHaveCount(0)
    await button(page, '1枚引く').click()
    await expect(page.locator('.card-btn')).toHaveCount(12)
    // Hidden hands also hide the log, which could name a drawn card.
    await expect(overlay.getByRole('log')).toHaveCount(0)
    await expect(overlay.locator('body')).not.toContainText('ゲスト')
    await button(page, '並べ替え').click()
    await button(page, '新しい札を前へ').click()
    await expect(page.locator('.card-btn').first()).toContainText('引')
    await button(page, '完了').click()
    await page.locator('.card-btn').first().click()
    await button(page, '出す').click()
    await expect(overlay.getByText('山札 0枚')).toBeVisible()
    await expect(overlay.getByText('引ける枚数 1枚')).toBeVisible()
    await noOverflow(overlay)
    await overlay.goto(original)
    await expect(overlay.getByRole('group', { name: /の公開手札/ })).toHaveCount(2)
    await noOverflow(overlay)
  } finally {
    await overlay.close()
  }
  await leave(page)
})

test('A stalled bot-only game stays paused on reload and restarts by request', async ({ page }) => {
  const settings = await room(page)
  await settings.getByLabel('公開範囲').selectOption('private')
  await button(page, 'ルールを調整').click()
  await settings.getByLabel(/配札/).fill('1')
  await settings.getByLabel(/デッキ数/).fill('1')
  await settings.getByLabel(/1組のジョーカー/).fill('0')
  await settings.getByLabel(/1組の札のリスト/).fill('4*4')
  await button(page, '設定を保存').click()
  await expect(settings).toBeHidden()
  await button(page, 'botを追加').click()
  await button(page, 'botを追加').click()
  await expect(page.getByText('初級bot 2', { exact: true })).toBeVisible()
  await button(page, '対局開始').click()
  page.once('dialog', (dialog) => dialog.accept())
  await button(page, '投了する').click()
  const resume = button(page, '対局を再開')
  await expect(resume).toBeVisible({ timeout: 20000 })
  const lines = page.getByRole('log', { name: '対局中の数譜' }).locator('div')
  const stalled = await lines.count()
  await page.reload()
  await expect(resume).toBeVisible()
  await expect(lines).toHaveCount(stalled)
  await resume.click()
  await expect(resume).toHaveCount(0)
  await expect(resume).toBeVisible({ timeout: 20000 })
  expect(await lines.count()).toBeGreaterThan(stalled)
})

test('A shared AssemblyScript rule adds single-card actions to a live game', async ({
  page,
  browser,
}) => {
  const name = '札の移動' + Date.now()
  await page.goto('/#/rules/compose/standard')
  await button(page, 'コード').click()
  await page.getByLabel('ファイル名', { exact: true }).fill('transfer')
  await button(page, 'ルールを追加').click()
  await page.getByLabel('AssemblyScript').fill(`
export function Available(): bool { return turnState["moved"] == "" }
export function One(): bool { return form.cards.length == 1 }
export function Give(): void {
  action.cards[0].move(players[(currentPlayer.seat+1)%players.length])
  turnState["moved"] = "1"
}
export function Drop(): void {
  action.cards[0].move(discard)
  turnState["moved"] = "1"
}
`)
  await page.getByLabel('編集するファイル').selectOption('')
  const toml = page.getByLabel('プリセットのTOML')
  await toml.fill(
    (await toml.inputValue()) +
      ['Give', 'Drop']
        .map(
          (fn) => `
[[actions]]
id="${fn.toLowerCase()}"
label="${fn === 'Give' ? '次の席に渡す' : '捨てる'}"
type="button"
onClick="${fn}"
visible={fn="Available"}
enabled={fn="One"}
inputs=[{name="cards",type="cards",label="対象",min=1,max=1}]
`,
        )
        .join(''),
  )
  await button(page, '保存').click()
  await page.getByLabel('作品名').fill(name)
  await button(page, '公開して保存').click()
  await expect(page.getByRole('link', { name: 'この版の共有リンク' })).toBeVisible({
    timeout: 25000,
  })
  const host = await page.context().newPage()
  const other = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    await room(host)
    await button(host, '設定を保存').click()
    await host.getByRole('link', { name: 'プリセットを選ぶ', exact: true }).click()
    await host.getByRole('article', { name }).getByRole('link', { name: /^開く/ }).click()
    await expect(host.getByRole('heading', { name: name + ' v1' })).toBeVisible()
    await button(host, '待合室に適用（非レート）').click()
    await expect(host.getByLabel('招待リンク', { exact: true })).toBeVisible({ timeout: 25000 })
    await other.goto(await host.getByLabel('招待リンク', { exact: true }).inputValue())
    await button(other, '参加する').click()
    await button(other, '準備完了').click()
    await button(host, '対局を始める').click()
    await expect(button(host, '捨てる')).toBeDisabled()
    await expect(host.locator('.card-btn')).toHaveCount(11)
    await button(host, '次の席に渡すの入力').click()
    await host.locator('.card-btn').first().click()
    await button(host, '次の席に渡す').click()
    await expect(host.locator('.card-btn')).toHaveCount(10)
    await expect(button(host, '捨てる')).toHaveCount(0)
    await button(host, 'パス').click()
    await expect(other.locator('.card-btn')).toHaveCount(12)
    await button(other, '1枚引く').click()
    await expect(other.locator('.card-btn')).toHaveCount(13)
    await button(other, '捨てるの入力').click()
    await other.locator('.card-btn').first().click()
    await button(other, '捨てる').click()
    await expect(other.locator('.card-btn')).toHaveCount(12)
    await expect(button(other, '1枚引く')).toBeDisabled()
    await expect(button(other, 'パス')).toBeEnabled()
    await noOverflow(other)
    other.once('dialog', (d) => d.accept())
    await button(other, '投了する').click()
    await expect(host.getByText('終局', { exact: true })).toBeVisible()
  } finally {
    await other.close()
    await host.close()
  }
})

async function reviewCut(page: Page) {
  await page.goto('/#/learn/editor')
  await page.getByLabel('自分の手札').fill('573')
  await page.getByLabel('CPUの手札').fill('K')
  await button(page, 'この局面から指す').click()
  await expect(button(page, 'パス')).toBeVisible()
  await page.keyboard.press('5')
  await page.keyboard.press('7')
  await button(page, '出す').click()
  await expect(page.locator('.card-btn')).toHaveCount(1)
  await expect(page.getByText('場は空です')).toBeVisible()
  await expect(button(page, 'パス')).toBeEnabled()
  await page.keyboard.press('3')
  await button(page, '出す').click()
  await expect(page.getByRole('heading', { name: '練習で出した数' })).toBeVisible()
  await page.getByRole('link', { name: '局後検討' }).click()
  await expect(page.getByRole('heading', { name: 'この局面の候補' })).toBeVisible()
}

test('Review shares batches for visible moves and retries incomplete responses', async () => {
  const requests: number[][] = []
  const read = decisionReader(async (indices) => {
    requests.push(indices)
    if (requests.length === 1) return []
    return indices.map((index) => ({ index }) as Decision)
  })
  await expect(read([1])).rejects.toThrow('手順が一致しません')
  const [visible, expanded] = await Promise.all([read([1, 2]), read([0, 1, 2, 3])])
  expect(requests).toEqual([[1], [1, 2], [0, 3]])
  expect(expanded.map((row) => row.index)).toEqual([0, 1, 2, 3])
  expect(visible).toEqual(expanded.slice(1, 3))
})

test('Review shows the same explanations on the next move and unvisited score rows', async ({
  page,
}) => {
  requireFeatures('learn')
  await reviewCut(page)
  const comment = page.locator('.actual > p')
  await expect(comment).toContainText('57は3×19')
  const log = page.getByRole('log', { name: '局後検討の数譜' })
  await log.scrollIntoViewIfNeeded()
  const notes = log.locator('.comment')
  await expect(notes.first()).toHaveText(await comment.innerText())
  await expect(notes.nth(1)).toContainText('上がりました')
  const second = await notes.nth(1).innerText()
  await button(page, '1手進む').click()
  await expect(comment).toHaveText(second)
  await page.getByLabel('次の手を隠して考える').check()
  await expect(page.getByText(second, { exact: true })).toHaveCount(0)
  await expect(log).toHaveCount(0)
  await page.getByLabel('次の手を隠して考える').uncheck()
  await expect(notes.nth(1)).toHaveText(second)
})

test('A practice position plays a 57 cut that keeps the turn and opens review', async ({
  page,
}) => {
  requireFeatures('learn')
  await reviewCut(page)
  const choices = page.getByRole('group', { name: '候補手を選択' })
  const preview = page.getByRole('region', { name: '選んだ候補' })
  await expect(choices.getByRole('button', { pressed: true })).toContainText('57')
  await expect(choices.getByRole('button', { pressed: true })).toContainText('本譜')
  await expect(preview.getByRole('img')).toHaveCount(2)
  await expect(preview).toContainText('上がりまでの手順')
  await expect(preview.getByRole('button', { name: '暗記リストに追加' })).toHaveCount(0)
  await choices.getByRole('button', { name: '3', exact: true }).press('Enter')
  await expect(preview.getByRole('img')).toHaveCount(1)
  await expect(preview.getByRole('img', { name: '3' })).toBeVisible()
  await preview.getByRole('button', { name: 'この手を試す' }).click()
  await expect(page.getByText('検討 1 / 32手')).toBeVisible()
  await button(page, '本譜に戻る').click()
  const predict = page.getByLabel('次の手を隠して考える')
  await predict.check()
  await expect(page.getByRole('heading', { name: '全員の手札' })).toHaveCount(0)
  await expect(page.getByRole('log')).toHaveCount(0)
  await expect(choices).toHaveCount(0)
  await button(page, '次の手と候補を見る').click()
  await expect(preview.getByRole('img')).toHaveCount(2)
  await expect(button(page, '数の性質を見る')).toBeVisible()
  await expect(page.getByRole('log')).toHaveCount(0)
  await button(page, '1手進む').click()
  await expect(button(page, '次の手と候補を見る')).toBeEnabled()
  await predict.uncheck()
  await expect(page.getByRole('log', { name: '局後検討の数譜' })).toBeVisible()
  await page.setViewportSize({ width: 360, height: 780 })
  await noOverflow(page)
})

test('Review keeps the board, comparisons and record tools accessible at different sizes', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.addInitScript(() => {
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({
        textSize: 140,
        cardSize: 140,
        theme: 'dark',
        fourColor: true,
      }),
    )
  })
  await reviewCut(page)
  const hands = page.getByRole('heading', { name: '全員の手札' })
  const actual = page.getByRole('heading', { name: '本譜の次の手' })
  const record = page.getByRole('region', { name: '対局の流れ' })
  await expect(page.getByLabel('相手の強さ').locator('option:checked')).toHaveText('中級（1575）')
  await expect(page.getByLabel('候補手の知識の範囲').locator('option[value="3"]')).toHaveText(
    '中級',
  )
  for (const label of [
    '数譜・勝率へ',
    '指し直しへ',
    '推定勝率',
    'ルールを変えて試す',
    'プレイヤーや手の種類で探す',
    'まとめて振り返る',
  ]) {
    await expect(page.getByText(label, { exact: true })).toHaveCount(0)
  }
  await expect(page.getByLabel('勝率グラフで局面を選択')).toHaveCount(0)
  for (const width of [1280, 769, 768, 767, 360]) {
    await page.setViewportSize({ width, height: 820 })
    await page.evaluate(() => document.fonts.ready)
    await noOverflow(page)
    const handBox = (await hands.boundingBox())!
    const moveBox = (await actual.boundingBox())!
    if (width >= 768) expect(moveBox.x).toBeGreaterThan(handBox.x + handBox.width)
    else expect(moveBox.y).toBeGreaterThan(handBox.y + handBox.height)
    await expect(record.getByRole('log')).toBeVisible()
    await expect(button(page, 'そのまま指す')).toBeEnabled()
  }
  await button(page, '次の手へ').click()
  await expect(actual).toBeInViewport()
  const compare = button(page, '5段階の候補を見比べる')
  await compare.press('Enter')
  const dialog = page.getByRole('dialog', { name: '5段階の候補を見比べる' })
  await expect(dialog.getByRole('table')).toBeVisible()
  await expect(dialog.getByRole('button', { name: '選んだ手を卓で試す' })).toBeEnabled()
  await noOverflow(page)
  await page.keyboard.press('Escape')
  await expect(compare).toBeFocused()
  await record.scrollIntoViewIfNeeded()
  await expect(record.getByRole('log')).toBeInViewport()
  await noOverflow(page)
  await button(page, '再生位置へ戻る').click()
  await expect(button(page, '1手進む')).toBeInViewport()
  await page.keyboard.press('ArrowRight')
  await expect(
    page.getByRole('group', { name: '候補手を選択' }).getByRole('button', { pressed: true }),
  ).toContainText('3')
})

test('Comparing the main number respects revolution, huge values and lone jokers', () => {
  const n = '9'.repeat(120)
  expect(beatsField(n + '2', n + '1', false)).toBe(true)
  expect(beatsField(n + '2', n + '1', true)).toBe(false)
  expect(beatsField('57', '57', true)).toBe(false)
  expect(beatsField('13', 'X', false)).toBe(false)
  expect(beatsField('2', 'X', true)).toBe(false)
  expect(beatsField('X', '13', true)).toBe(true)
  expect(beatsField('X', 'X', true)).toBe(true)
})

test('Tower notation preserves each exponent, X declarations and factor boundaries', () => {
  const hand = ['7s', '6s', '8d', '2d', 'X', '3h', 'X']
  const order = hand.map((_, i) => i)
  const text = '768=2^X^3*X|X=2|X=3'
  const selection = readPlay(text, hand, order, true, false)
  const made = draft(selection.tokens, hand, selection.declared, 10, false)
  expect(made.complete).toBe(true)
  expect(made.text).toBe('768=2^2^3*3')
  expect(made.action.factors).toEqual([
    { cards: ['2d'], exponent: ['X'], tower: [['3h']] },
    { cards: ['X'], exponent: [] },
  ])
  expect(compose(hand, made.action)).toEqual(selection)
  expect(writePlay(selection.tokens, hand, selection.declared, false)).toBe(text)
  for (const invalid of ['768=2^^3', '768=2^3^', '7=6^8^2^3^X'])
    expect(() => readPlay(invalid, hand, order, true, false)).toThrow()
})

test('Manual order and typed plays distinguish physical duplicates', () => {
  const faces = ['Qh', 'Kh', 'As', '2c', '8h', '3d', 'X']
  const natural = faces.map((_, i) => i)
  const asNumbers = (s: string) => readPlay(s, faces, natural, true, false, true)
  expect(asNumbers('１２，１３').tokens).toEqual([0, 1])
  expect(asNumbers('1 2 13').tokens).toEqual([2, 3, 1])
  expect(asNumbers('８=２³').tokens).toEqual([4, '=', 3, '^', 5])
  expect(readPlay('8=2³', faces, natural, true, false)).toEqual(asNumbers('8=2^3'))
  expect(() => asNumbers('1213')).toThrow('区切って')
  const marked = writePlay([0, 6, 1], faces, { 6: 12 }, false, true, true)
  expect(marked).toBe('12♥ X 13♥|X=12')
  expect(asNumbers(marked)).toEqual({ tokens: [0, 6, 1], declared: { 6: 12 } })
  const hand = ['2c', 'X', '8h', 'X', '2c']
  const order = [2, 4, 3, 1, 0]
  const selected = readPlay('８=２^Ｘ|Ｘ=３', hand, order, true, false)
  expect(selected.tokens).toEqual([2, '=', 4, '^', 3])
  const made = draft(selected.tokens, hand, selected.declared, 10, false)
  expect(made.complete).toBe(true)
  expect(made.text).toBe('8=2^3')
  expect(made.action.jokers).toEqual([3])
  expect(writePlay(selected.tokens, hand, selected.declared, false)).toBe('8=2^X|X=3')
  expect(writePlay(selected.tokens, hand, selected.declared, false, true)).toBe('8♥=2♣^X|X=3')
  const suits = ['3h', '3s', '3h', 'Qd']
  const slots = [0, 1, 2, 3]
  expect(readPlay('３３h３♥️ＱＤ', suits, slots, false, true).tokens).toEqual([1, 0, 2, 3])
  expect(() => readPlay('3d', suits, slots, false, true)).toThrow('3♦')
  expect(() => readPlay('Xh', hand, order, false, true)).toThrow('スート')
  const partial = writePlay([3, 1], hand, { 1: 0 }, false)
  expect(partial).toBe('XX|X=?|X=0')
  expect(readPlay(partial, hand, order, true, false)).toEqual({
    tokens: [3, 1],
    declared: { 1: 0 },
  })
  expect(remapOrder(hand, order, ['2c', 'X', '2c', 'X'])).toEqual([0, 1, 3, 2])
  expect(() => readPlay('X2|X=14', hand, order, true, false)).toThrow()
  const zero = readPlay('X2|X=0', hand, order, true, false)
  expect(draft(zero.tokens, hand, zero.declared, 10, false).leadingZero).toBe(true)
})

async function handLabels(page: Page) {
  return page
    .locator('.card-btn [role="img"]')
    .evaluateAll((cards) => cards.map((card) => card.getAttribute('aria-label')))
}

async function startSolo(page: Page) {
  await room(page)
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await button(page, '対局開始').click()
  await expect(button(page, 'パス')).toBeEnabled()
}

test('A keyboard player can group, undo and move cards without changing a play', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 720 })
  await startSolo(page)
  const cards = page.locator('.card-btn')
  const original = await handLabels(page)
  await cards.first().focus()
  await page.keyboard.press('End')
  await expect(cards.last()).toBeFocused()
  await page.keyboard.press('Enter')
  await page.keyboard.press('Home')
  await page.keyboard.press('Space')
  await expect(page.locator('.card-btn[aria-pressed=true]')).toHaveCount(2)
  const picked = page.locator('.card-btn[aria-pressed=true] [role="img"]')
  const chosen = async () =>
    (await picked.evaluateAll((cards) => cards.map((c) => c.getAttribute('aria-label')))).sort()
  const text = await chosen()
  await button(page, '並べ替え').click()
  await button(page, '選択順にまとめる').click()
  expect(await handLabels(page)).toEqual([original.at(-1), ...original.slice(0, -1)])
  await button(page, '並びを1つ戻す').click()
  expect(await handLabels(page)).toEqual(original)
  await button(page, '完了').click()
  await cards.first().focus()
  await page.keyboard.press('Alt+End')
  await expect(cards.last()).toBeFocused()
  expect(await handLabels(page)).toEqual([...original.slice(1), original[0]])
  await page.keyboard.press('Alt+ArrowLeft')
  await expect(cards.nth(9)).toBeFocused()
  expect(await chosen()).toEqual(text)
  await expect(page.getByLabel('手札の順序')).toHaveValue('manual')
  const arranged = await handLabels(page)
  await button(page, '1枚引く').click()
  await expect(cards).toHaveCount(12)
  expect((await handLabels(page)).slice(0, 11)).toEqual(arranged)
  expect(await chosen()).toEqual(text)
  await page.setViewportSize({ width: 360, height: 780 })
  // Wait for the resize observer to fit six cards in each row.
  await expect
    .poll(() =>
      cards.evaluateAll(
        (list) => list[5].getBoundingClientRect().top === list[0].getBoundingClientRect().top,
      ),
    )
    .toBe(true)
  await cards.first().focus()
  await page.keyboard.press('ArrowDown')
  await expect(cards.nth(6)).toBeFocused()
  await page.keyboard.press('Alt+ArrowUp')
  await expect(cards.first()).toBeFocused()
  expect(await chosen()).toEqual(text)
  await noOverflow(page)
  await leave(page)
})

test('Touch sorting supports two taps, a cross-row drag, and cancellation', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 360, height: 780 }, hasTouch: true })
  try {
    await startSolo(page)
    const cards = page.locator('.card-btn')
    const labels = await handLabels(page)
    await button(page, '並べ替え').tap()
    await cards.first().tap()
    await cards.last().tap()
    expect(await handLabels(page)).toEqual([...labels.slice(1), labels[0]])
    await button(page, '並びを1つ戻す').tap()
    expect(await handLabels(page)).toEqual(labels)
    const cdp = await page.context().newCDPSession(page)
    const center = (i: number) =>
      cards.nth(i).evaluate((card) => {
        const rect = card.getBoundingClientRect()
        return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 }
      })
    async function drag(end: 'touchEnd' | 'touchCancel') {
      await cdp.send('Input.dispatchTouchEvent', {
        type: 'touchStart',
        touchPoints: [await center(0)],
      })
      await cdp.send('Input.dispatchTouchEvent', {
        type: 'touchMove',
        touchPoints: [await center(8)],
      })
      await cdp.send('Input.dispatchTouchEvent', { type: end, touchPoints: [] })
    }
    await drag('touchCancel')
    expect(await handLabels(page)).toEqual(labels)
    await drag('touchEnd')
    await expect
      .poll(() => handLabels(page))
      .toEqual([...labels.slice(1, 9), labels[0], ...labels.slice(9)])
    await expect(page.locator('.card-btn[aria-pressed=true]')).toHaveCount(0)
    await button(page, '完了').tap()
    await cards.nth(8).tap()
    await expect(cards.nth(8)).toHaveAttribute('aria-pressed', 'true')
    await noOverflow(page)
    await leave(page)
  } finally {
    await page.close()
  }
})

test('Review navigates from the score and retains a masked URL', async ({ page, browser }) => {
  const config = await room(page)
  await button(page, 'ルールを調整').click()
  await config.getByLabel(/配札/).fill('3')
  await config.getByLabel(/1組の札のリスト/).fill('8*X')
  await button(page, '設定を保存').click()
  await expect(config).toBeHidden()
  const other = await browser.newPage()
  try {
    await other.goto(page.url())
    await button(other, '参加する').click()
    await button(other, '準備完了').click()
    await button(page, '対局開始').click()
    await button(page, '1枚引く').click()
    await expect(button(page, '1枚引く')).toBeDisabled()
    await button(page, 'パス').click()
    await expect(button(other, '1枚引く')).toBeEnabled()
    await other.locator('.card-btn').first().click()
    await button(other, '出す').click()
    await expect(other.locator('.card-btn')).toHaveCount(2)
    await expect(button(other, 'パス')).toBeEnabled()
    await expect(other.getByText('場は空です')).toBeVisible()
    await expect(other.getByText('引ける枚数 2枚')).toBeVisible()
    await expect(button(page, 'パス')).toHaveCount(0)
    for (const card of await other.locator('.card-btn').all()) await card.click()
    await expect(other.getByLabel('宣言')).toHaveCount(2)
    for (const declaration of await other.getByLabel('宣言').all())
      await declaration.selectOption({ label: '4' })
    await button(other, '出す').click()
    // The log keeps the declaration, but all returned cards stay face down.
    await expect.poll(() => other.locator('.card-btn').count()).toBeGreaterThan(2)
    await expect(page.getByRole('log', { name: '対局中の数譜' })).toContainText('XX,P(?')
    await expect(page.getByRole('group', { name: /の公開手札/ })).toHaveCount(0)
    await expect(page.getByText(/捨て札/)).toHaveCount(0)
    await leave(page)
    await expect(other.getByRole('link', { name: '4手目を検討' })).toHaveAttribute('href', /\/3$/)
    await page.getByRole('link', { name: '局後検討' }).click()
    const log = page.getByRole('log', { name: '局後検討の数譜' })
    await log.getByRole('button', { name: 'この手を見直す' }).last().click()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/3$/)
    await expect(page.getByText('場は空です')).toBeVisible()
    await expect(page.getByText('引ける枚数 2枚')).toBeVisible()
    await button(page, '1手戻る').click()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/2$/)
    await expect(page.getByText('引ける枚数 1枚')).toBeVisible()
    await page.setViewportSize({ width: 360, height: 780 })
    await button(page, '最後へ').click()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/5$/)
    await expect(page.getByRole('log').locator('[aria-current="step"]')).toHaveCount(1)
    await button(page, '最初へ').click()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/0$/)
    await page.getByRole('slider', { name: '局面' }).fill('1')
    await expect(page.getByLabel('手数を指定')).toHaveValue('1')
    await page.getByLabel('次の手を隠して考える').check()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/1\/hand$/)
    await expect(log).toHaveCount(0)
    await page.reload()
    await expect(page.getByLabel('手数を指定')).toHaveValue('1')
    await expect(page.getByRole('heading', { name: '手番の人の手札' })).toBeVisible()
    await expect(button(page, 'そのまま指す')).toBeEnabled()
    await noOverflow(page)
  } finally {
    await other.close()
  }
})

test('A host builds a custom bot and edits invalidate the previous build', async ({ page }) => {
  const validations: string[][] = []
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => {
      const { op, data } = JSON.parse(String(payload))
      if (op === 'rules.build') validations.push(Object.keys(data.project))
    })
  })
  await room(page)
  await button(page, '設定を保存').click()
  await expect(page.getByLabel('対局するbot').locator('optgroup[label=公式bot] option')).toHaveText(
    ['入門bot（1425）', '初級bot（1500）', '中級bot（1575）', '上級bot（1650）', '達人bot（1725）'],
  )
  await page.getByLabel('対局するbot').selectOption('custom')
  const source = page.getByLabel('AssemblyScript', { exact: true })
  await expect(source).toHaveValue(/export function choose/)
  await page.getByLabel('SDKのlevel').selectOption('5')
  await page.getByLabel('botのお手本と公開作品').selectOption('prime')
  await button(page, 'コードを読み込む').click()
  await expect(source).toHaveValue(/function prepareNumbers/)
  await expect(page.getByRole('link', { name: 'bot SDK' })).toHaveAttribute(
    'href',
    '#/guide/bot-sdk',
  )
  await expect(page.getByLabel('SDKのlevel')).toHaveValue('5')
  await page.evaluate(() => {
    document.documentElement.style.fontSize = '125%'
    document.documentElement.dataset.theme = 'dark'
  })
  for (const width of [360, 767, 768, 1280]) {
    await page.setViewportSize({ width, height: 780 })
    await noOverflow(page)
  }
  const add = button(page, 'botを追加')
  await expect(add).toBeDisabled()
  await button(page, 'ビルドする').press('Enter')
  await expect(add).toBeEnabled({ timeout: 20000 })
  await source.fill('export function choose(): i32 { return 0 }')
  await button(page, 'ビルドする').click()
  await expect(
    page.getByRole('alert').filter({ hasText: 'choose(level: i32, seed: i32)' }),
  ).toBeVisible({ timeout: 20000 })
  expect(validations).toEqual([['bot'], ['bot']])
  await expect(add).toBeDisabled()
  await source.fill(`import { json, submit } from './sdk'
export function choose(level: i32, seed: i32): i32 {
  return submit(json(0))
}`)
  await expect(add).toBeDisabled()
  await button(page, 'ビルドする').click()
  await expect(add).toBeEnabled({ timeout: 20000 })
  await add.click()
  await expect(page.getByRole('listitem').filter({ hasText: '達人bot 1' })).toContainText('自作')
})

test('composite rooms require factorization while retaining the three specials', async ({
  page,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({ textSize: 140, cardSize: 140, theme: 'dark', fourColor: true }),
    ),
  )
  const config = await room(page)
  const select = config.getByLabel('公式プリセット')
  await expect(select.locator('option')).toHaveCount(5)
  await select.selectOption({ label: '合成数大富豪' })
  await expect(select).toHaveValue('composite')
  await button(page, 'ルールを調整').click()
  const kinds = config.getByRole('group', { name: /式なしで出せる数/ })
  await expect(kinds.getByRole('checkbox', { checked: true })).toHaveCount(0)
  for (const name of ['合成数出し', '57で場を流す', '1729で革命'])
    await expect(config.getByRole('checkbox', { name, exact: true })).toBeChecked()
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    expect(await config.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBe(true)
  }
  const plain = kinds.getByRole('checkbox', { name: '合成数', exact: true })
  await plain.press('Space')
  await expect(config.getByText('公式の設定から変更あり')).toBeVisible()
  await button(page, '公式の設定に戻す').click()
  await expect(plain).not.toBeChecked()
  await button(page, '設定を保存').click()
  await button(page, 'ルールの詳細').click()
  const guide = page.getByRole('dialog', { name: 'ルールを確認' })
  await expect(guide.getByRole('heading', { name: '合成数大富豪' })).toBeVisible()
  await expect(guide.getByText('合成数（素因数分解の式が必要）')).toBeVisible()
  for (const name of ['Xの1枚出し', 'グロタンカット', 'ラマヌジャン革命'])
    await expect(guide.getByText(name, { exact: true })).toBeVisible()
})

test('room rule options can be reset and reviewed against the official preset', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 820 })
  const config = await room(page)
  await button(page, 'ルールを調整').click()
  const half = config.getByRole('checkbox', { name: '半素数', exact: true })
  await half.check()
  await expect(config.getByText('公式の設定から変更あり')).toBeVisible()
  await button(page, '公式の設定に戻す').click()
  await expect(half).not.toBeChecked()
  await half.check()
  await config.getByLabel('誤宣言で引く枚数').selectOption('fixed')
  await config.getByLabel('誤宣言の指定枚数').fill('2')
  await button(page, '設定を保存').click()
  await expect(page.getByLabel('対局するbot').locator('option[value=normal]')).toHaveText('中級bot')
  await button(page, '素数・半素数・誤宣言で2枚').click()
  const guide = page.getByRole('dialog', { name: 'ルールを確認' })
  await expect(guide.getByText(/出した枚数 → 2枚/)).toBeVisible()
  await expect(guide.getByText(/A〜K各4枚、Xを2枚/)).toBeVisible()
  expect(await guide.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBe(true)
  await page.keyboard.press('Escape')
  await expect(guide).toBeHidden()
})

test('room settings keep advanced controls separate and the rule guide reflows on small screens', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  const config = await room(page)
  const roomName = await config.getByLabel('部屋名', { exact: true }).boundingBox()
  const preset = await config.getByLabel('公式プリセット').boundingBox()
  const first = await config.getByLabel('先手').boundingBox()
  expect(preset!.y + preset!.height).toBeLessThan(roomName!.y)
  expect(roomName!.x + roomName!.width).toBeLessThan(first!.x)
  await expect(config.getByLabel('デッキ数')).toBeHidden()
  await button(page, 'ルールを調整').click()
  const decks = await config.getByLabel('デッキ数').boundingBox()
  const dealInput = await config.getByLabel('配札', { exact: true }).boundingBox()
  expect(dealInput!.x + dealInput!.width).toBeLessThan(decks!.x)
  await button(page, 'Aを1枚減らす').click()
  await expect(config.getByText('1組 53枚')).toBeVisible()
  await expect(button(page, 'ルールだけ元に戻す')).toBeVisible()
  await button(page, 'ルールだけ元に戻す').click()
  await expect(config.getByText('1組 54枚')).toBeVisible()
  for (const width of [769, 768, 767, 360]) {
    await page.setViewportSize({ width, height: 820 })
    expect(await config.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBe(true)
  }
  await button(page, '設定を保存').click()
  await page.setViewportSize({ width: 1280, height: 900 })
  await button(page, 'ルールの詳細').click()
  const guide = page.getByRole('dialog', { name: 'ルールを確認' })
  const heading = (name: string) => guide.getByRole('heading', { name, exact: true }).boundingBox()
  const deal = await heading('配札と進行')
  const kinds = await heading('数の判定')
  const deck = await heading('デッキ')
  expect(deal!.x).toBeLessThan(kinds!.x)
  expect(kinds!.x).toBeLessThan(deck!.x)
  await guide.getByLabel('比較する公式プリセット').selectOption('beginner')
  await expect(guide.getByRole('list')).toBeVisible()
  await guide.getByLabel('概要と変更点だけ').check()
  const preview = guide.getByLabel('ルール説明のプレビュー')
  await expect(preview).toBeVisible()
  await expect(preview).toHaveValue(/初心者向け/)
  await expect(preview).not.toHaveValue(/使用する基本ルール/)
  await page.keyboard.press('Escape')
  await expect(button(page, 'ルールの詳細')).toBeFocused()
})

test('a waiting-room preview uses a private server trial and expires on reconnect', async ({
  page,
}) => {
  const operations: string[] = []
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => {
      const { op, data } = JSON.parse(String(payload))
      if (op === 'trial.run') operations.push(data.command.op)
      if (op === 'trial.close' || op === 'play.action' || op === 'play.config') operations.push(op)
    })
  })
  const modal = await room(page)
  await button(page, '保存前に試す').click()
  await button(page, '開始する').click()
  await button(page, 'botで1手').click()
  await expect(modal.getByText(/1手目 \/ 512/)).toBeVisible()
  await expect(modal.getByRole('heading', { name: /手順と配札番号/ })).toBeVisible()
  await expect(button(page, '配札直後に戻す')).toBeEnabled()
  await button(page, '1手戻す').click()
  await expect(button(page, '1手進める')).toBeEnabled()
  await button(page, '観戦者の視点').click()
  await expect(button(page, '手番に戻る')).toBeVisible()

  const reconnected = page.waitForEvent('websocket')
  await page.evaluate(() => window.dispatchEvent(new Event('offline')))
  await reconnected
  await button(page, '1手進める').click()
  await expect(modal.getByRole('alert')).toContainText('試し対局を開始し直してください')
  await button(page, '開始する').click()
  await expect(button(page, 'botで1手')).toBeEnabled()
  await button(page, '編集に戻る').click()
  await expect(button(page, '保存前に試す')).toBeFocused()
  expect(operations).toEqual(['start', 'auto', 'seek', 'spectate', 'start', 'trial.close'])
})

test('a second user can play against two separately published bots with the official composite preset', async ({
  page,
  browser,
}) => {
  await page.goto('/#/bots/composite')
  const source = page.getByLabel('botのAssemblyScript')
  await expect(source).toHaveValue(/function choose/)
  await source.fill(
    'import { submit } from "./sdk"\nexport function choose(l:i32,s:i32):i32 { return submit(\'{"id":"pass"}\') }',
  )
  await button(page, 'ビルドする').press('Enter')
  const publish = button(page, '公開する')
  await expect(publish).toBeVisible()
  const names = ['合成テストA', '合成テストB']
  for (const name of names) {
    await page.getByLabel('作品名', { exact: true }).filter({ visible: true }).fill(name)
    page.once('dialog', (d) => d.accept())
    await publish.click({ timeout: 25000 })
    await expect(
      page.getByLabel('botのお手本と公開作品').locator('option').filter({ hasText: name }),
    ).toHaveCount(1)
  }
  const peer = await browser.newPage()
  try {
    const config = await room(peer)
    await config.getByLabel('公式プリセット').selectOption('composite')
    await button(peer, '設定を保存').click()
    const pick = peer.getByLabel('対局するbot')
    for (const name of names) {
      const opt = pick.locator('option').filter({ hasText: name })
      await expect(opt).toHaveCount(1)
      await pick.selectOption((await opt.getAttribute('value'))!)
      await button(peer, 'botを追加').click()
      await expect(peer.getByRole('listitem').filter({ hasText: name })).toContainText('公開bot v1')
    }
    for (const width of [360, 767, 768, 769, 1280]) {
      await peer.setViewportSize({ width, height: 820 })
      await noOverflow(peer)
    }
    await peer.getByText(/^先手を選ぶ/).click()
    await peer.getByLabel('最初に出す人').selectOption('1')
    await button(peer, '先手を変更').click()
    await expect(peer.getByRole('listitem').filter({ hasText: names[0] })).toContainText('先手')
    await button(peer, '対局開始').click()
    const log = peer.getByRole('log', { name: '対局中の数譜' })
    for (const name of names) await expect(log).toContainText(name)
    await expect(button(peer, 'パス')).toBeEnabled()
  } finally {
    await peer.close()
  }
})
