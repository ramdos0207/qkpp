import { expect, test, type Page } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import { beatsField, draft, eventLabel, readPlay, remapOrder, writePlay } from '../src/play/draft'
import { preset, type Module, type MoveRecord, type View } from '../src/rules/types'
import builtins from '../src/rules/builtins.json' with { type: 'json' }
import { fieldHint, selectionHint } from '../src/play/conditions'
import { handFlow } from '../src/play/flow'
import { arrivals } from '../src/play/arrivals'
import { RuleHistory, settingsKey } from '../src/play/ruleHistory'
import { positions } from '../src/play/replay'
import { queueRefresh } from '../src/play/refresh'
import { timeToWarn } from '../src/play/alerts'

function button(page: Page, name: string) {
  return page.getByRole('button', { name, exact: true })
}

test('Extra draws keep the original move, credit seat zero and count only dealt cards', () => {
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
  const target = { ...play, drawTo: 0, drawRequested: 2 }
  const log = [play, { ...target, drawCount: 1, clear: true }, target]
  expect(eventLabel(log[1], [{ name: '青' }])).toBe(
    '場流し・1席（青）に追加ドロー1枚（指定2枚・山札不足）',
  )
  expect(eventLabel(log[2])).toContain('1席に追加ドロー0枚')
  expect(positions(log, 1, 'extra', new Set())).toEqual([1, 2])
  expect(positions(log, 0, 'extra', new Set())).toEqual([])
  expect(positions(log, -1, 'draw', new Set())).toEqual([])
  expect(handFlow(log, 0, 0, 6, false).counts).toEqual([5, 5, 6, 6])
  expect(handFlow(log, 1, 0, 6, true).extra).toBe(1)
  expect(handFlow(log, 0, 1, 2, false).counts).toEqual([5, 4, 3, 2])
  const recent: MoveRecord[] = [
    { ...play, seat: 0, penalty: true, drawn: ['2d'] },
    { ...play, action: { type: 'give', cards: ['2d'] }, giveTo: 0 },
    ...log,
    { ...play, seat: 0, action: { type: 'draw' }, drawn: ['2d'] },
  ]
  expect([...arrivals(recent, 0, 0, 6)]).toEqual([
    [5, '引'],
    [4, '追'],
    [3, '受'],
    [2, '罰'],
  ])
  expect([...arrivals(recent, 2, 0, 6)]).toEqual([
    [5, '引'],
    [4, '追'],
  ])
  recent.push({ ...play, seat: 0, action: { type: 'pass' } })
  expect(arrivals(recent, 0, 0, 6).size).toBe(0)
})

test('Temporary table limits track accepted plays, pass clears and a finishing equation', () => {
  const cfg = preset()
  function rule(name: string) {
    cfg.modules = [(builtins as Module[]).find((m) => m.name === name)!]
  }
  const play: MoveRecord = {
    seat: 1,
    action: { type: 'play', cards: ['Jh'] },
    value: '11',
    text: 'J',
    clear: false,
    penalty: false,
    out: false,
    revolution: false,
    drawn: [],
  }
  const pass: MoveRecord = { ...play, seat: 0, action: { type: 'pass' }, text: 'P' }
  const view: View = {
    turn: 0,
    rank: [],
    left: [],
    passed: [],
    hands: [['Jh', '2c', '3h'], ['?']],
    field: { seat: 1, cards: ['Jh'], jokers: [], value: '11', stair: false },
    revolution: false,
    drew: false,
    remaining: 1,
    finished: false,
    log: [
      { ...play, action: { type: 'play', cards: ['7h'] } },
      pass,
      play,
      { ...play, penalty: true, action: { type: 'play', cards: ['4s'] } },
    ],
  }
  rule('同じマークで縛り')
  expect(fieldHint(cfg, view, true, false)).toContain('先頭は♥')
  expect(selectionHint(cfg, view, ['2c'], '2')).toContain('先頭は♥')
  expect(selectionHint(cfg, view, ['X'], 'X')).toBe('')
  cfg.params.lockMark = 1
  expect(selectionHint(cfg, view, ['3d'], '3')).toBe('')
  rule('一手だけ札を禁止')
  expect(selectionHint(cfg, view, ['Jh'], '11')).toContain('J・Q・K')
  view.log.push({ ...pass, clear: true })
  view.field = null
  expect(selectionHint(cfg, view, ['Jh'], '11')).toBe('')
  rule('前の場の札を封じる')
  expect(selectionHint(cfg, view, ['Jh'], '11')).toContain('Jは不可')
  view.hands[0] = ['6h', '2c', '3h']
  view.log.push({ ...play, action: { type: 'play', cards: ['6c'] }, clear: true })
  expect(selectionHint(cfg, view, ['6h'], '6=2*3', 3)).toBe('')
  rule('次の人が2枚引く')
  expect(selectionHint(cfg, view, ['2c'], '2')).toContain('次の席に追加ドロー1枚（山札不足）')
  cfg.params.drawSeat = 2
  expect(selectionHint(cfg, view, ['2c'], '2')).toContain('対象がいません')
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

test('Preset catalog opens editable presets and keeps rule parameters in drafts and published versions', async ({
  page,
}) => {
  const name = '組み合わせ' + Date.now()
  await page.goto('/#/rules')
  const tabs = page.getByRole('navigation', { name: '名前付きルール' })
  await expect(tabs.getByRole('button')).toHaveText(['プリセット', 'ルール'])
  await expect(button(page, 'プリセット')).toHaveAttribute('aria-pressed', 'true')
  const title = page.getByLabel('プリセット名', { exact: true })
  await expect(title).toHaveCount(0)
  await button(page, 'プリセットを新規作成').click()
  await title.fill(name)
  await page.getByText('基本ルールを確認・変更', { exact: false }).click()
  await page.getByRole('checkbox', { name: '同じ枚数で返す', exact: true }).check()
  await page.getByText('基本ルールを選ぶ', { exact: false }).click()
  await page.getByLabel('ルールを追加', { exact: true }).selectOption({ label: '出す枚数の上限' })
  const limit = page.getByLabel('1回に出せる枚数', { exact: true })
  await limit.fill('5')
  await button(page, '下書き保存').click()
  await button(page, 'プリセット一覧へ戻る').click()
  await button(page, 'ルール').click()
  await expect(page.getByText(name, { exact: true })).toHaveCount(0)
  await button(page, 'プリセット').click()
  await button(page, '編集を再開').click()
  await expect(limit).toHaveValue('5')
  await button(page, '公開する').click()
  const item = page.getByRole('link', { name, exact: true })
  await item.click()
  await expect(title).toHaveValue(name)
  await expect(limit).toHaveValue('5')
  await page.reload()
  await expect(limit).toHaveValue('5')
  await button(page, 'ルール').click()
  await expect(item).toHaveCount(0)
  await button(page, '条件で作る').click()
  await button(page, '条件を試す').click()
  await button(page, 'プリセットに追加').click()
  await expect(title).toHaveValue(name)
  await expect(limit).toHaveValue('5')
  await expect(button(page, 'QKで場を流すを編集')).toBeVisible()
  await button(page, 'プリセット一覧へ戻る').click()
  const published = page.locator('article').filter({ has: item })
  await published.getByText('その他の操作').click()
  await published.getByRole('button', { name: '削除', exact: true }).click()
  await published.getByRole('button', { name: '削除を確定' }).click()
  await expect(item).toHaveCount(0)
})

test('Rule catalogs offer editable AssemblyScript for both conditions and settings', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 780 })
  await page.goto('/#/rules/named')
  await expect(button(page, 'ルール')).toHaveAttribute('aria-pressed', 'true')
  await noOverflow(page)
  await page.getByLabel('公式ルールのコードを開く').selectOption('cut57')
  await expect(page.getByLabel('AssemblyScript', { exact: true })).toHaveValue(
    /export function rule/,
  )
  await button(page, 'ルール一覧へ戻る').click()
  for (const method of ['条件で作る', '設定で作る']) {
    await button(page, method).click()
    const name = page.getByLabel('ルール名', { exact: true })
    const original = await name.inputValue()
    await button(page, 'コードを直接編集').click()
    await expect(name).toHaveValue(original)
    await expect(page.getByLabel('AssemblyScript', { exact: true })).toHaveValue(
      method === '条件で作る' ? /export function rule/ : /export function policy/,
    )
    await noOverflow(page)
    await button(page, 'ルール一覧へ戻る').click()
  }
})

test('Unsaved rules reach a private room, a reviewed host draft and a real bot match', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 780 })
  const secret = 'private-' + randomUUID().slice(0, 8)
  async function bring(blank = true) {
    await page.goto('/#/rules')
    await button(page, blank ? 'プリセットを新規作成' : '素数大富豪').click()
    await page.getByLabel('プリセット名', { exact: true }).fill(secret)
    await button(page, 'プレイで使う').click()
    await expect(page.getByRole('heading', { name: '作成したルールで対局' })).toBeVisible()
  }
  await bring()
  await expect(page.getByLabel('公開範囲')).toHaveValue('private')
  await expect(page.getByLabel('部屋名', { exact: true })).toHaveValue('')
  await noOverflow(page)
  await button(page, 'このルールで部屋を作る').click()
  await expect(button(page, '設定を変更')).toBeVisible()
  await expect(page.getByText('空のゲーム', { exact: true })).toBeVisible()
  await expect(page.locator('body')).not.toContainText(secret)
  const code = page.getByRole('dialog', { name: '招待リンクのQRコード' })
  await expect(code).toHaveCount(0)
  await button(page, '招待リンクのQRコードを表示').click()
  await expect(code).toContainText('招待鍵を含みます')
  await expect(code.getByRole('img')).toHaveAttribute('src', /^data:image\/png;/)
  await noOverflow(page)
  await code.getByRole('button', { name: '閉じる' }).click()
  await expect(code).toHaveCount(0)
  const url = page.url()
  await bring(false)
  await button(page, '今の待合室').click()
  await button(page, '待合室で設定を確認').click()
  await expect(page).toHaveURL(url)
  const modal = page.getByRole('dialog', { name: '部屋の設定' })
  await expect(modal.getByLabel('公式プリセット')).toHaveValue('standard')
  const seconds = modal.getByLabel('持ち時間（秒）')
  const clock = modal.getByRole('combobox', { name: '時計', exact: true })
  await modal.getByRole('button', { name: '30秒', exact: true }).click()
  await expect(seconds).toHaveValue('30')
  await clock.selectOption('fischer')
  await modal.getByRole('button', { name: '3分＋5秒' }).click()
  await expect(seconds).toHaveValue('180')
  await modal.getByLabel('1手ごとの加算（秒）').fill('8')
  await clock.selectOption('perTurn')
  await expect(seconds).toHaveValue('30')
  await clock.selectOption('fischer')
  await expect(modal.getByLabel('1手ごとの加算（秒）')).toHaveValue('8')
  await noOverflow(page)
  await modal.getByRole('button', { name: '閉じる', exact: true }).click()
  await expect(page.getByText('空のゲーム', { exact: true })).toBeVisible()
  await bring()
  await button(page, 'botと対局').click()
  await button(page, 'このルールでbotと対局').click()
  await expect(button(page, '選んだ札を編集')).toBeVisible()
  await expect(button(page, '引く')).toHaveCount(0)
  await expect(button(page, '分解する')).toHaveCount(0)
  await button(page, '選んだ札を編集').click()
  await button(page, 'まとめて追加').click()
  await button(page, '選択に反映').click()
  await button(page, '出す').click()
  await expect(page.getByRole('heading', { name: '対局結果' })).toBeVisible()
  await page.getByText('手札の推移と行動の内訳').click()
  await expect(page.getByRole('slider', { name: '手札の推移で手を選ぶ' })).toBeVisible()
  await page.getByRole('button', { name: /最多.*枚を出した手/ }).click()
  await expect(page.getByRole('link', { name: 'この手の直前から検討' })).toBeVisible()
  await noOverflow(page)
  await button(page, 'すぐに再戦').click()
  await expect(page.getByText('第2局', { exact: true })).toBeVisible()
  await expect(button(page, '選んだ札を編集')).toBeVisible()
  await leave(page)
  await expect(page.getByRole('link', { name: '第1局の結果' })).toBeVisible()
  await button(page, 'ルールを確認・再利用').click()
  await page.getByLabel('比較する公式プリセット').selectOption('classic')
  await button(page, 'このルールで対局').click()
  await expect(button(page, 'このルールで部屋を作る')).toBeVisible()
  await expect(page.getByLabel('部屋名', { exact: true })).toHaveValue('')
})
async function leave(page: Page) {
  page.once('dialog', (dialog) => dialog.accept())
  await button(page, '途中退出').click()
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
  const gate = {
    hold: false,
    loseChatAck: false,
    actions: 0,
    replies,
    release() {
      gate.hold = false
      for (const send of replies.splice(0)) send()
    },
  }
  await page.routeWebSocket('**/api/ws', (client) => {
    const server = client.connectToServer()
    const pending = new Map<number, string>()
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
    await expect(button(mirror, '引く')).toBeEnabled()
    await page.locator('.card-btn').first().click()
    gate.hold = true
    await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
    await expect.poll(() => gate.replies.length).toBe(1)
    await button(mirror, '引く').click()
    await expect(button(mirror, 'ドロー済み')).toBeDisabled()
    await page.evaluate(() =>
      window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true })),
    )
    gate.replies.shift()!()
    await expect.poll(() => gate.replies.length).toBe(1)
    await expect(page.getByText('最新の局面を確認中')).toBeVisible()
    await expect(button(page, '途中退出')).toBeDisabled()
    await expect(page.getByRole('timer')).toHaveCount(0)
    await page.keyboard.press('p')
    gate.release()
    await expect(button(page, 'ドロー済み')).toBeDisabled()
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

test('A penalty in another tab cancels pending declarations and interrupted touch sorting', async ({
  browser,
}) => {
  const context = await browser.newContext({
    viewport: { width: 360, height: 780 },
    hasTouch: true,
  })
  const page = await context.newPage()
  try {
    const settings = await room(page)
    await settings.getByText('ルールの詳細').click()
    await settings.getByLabel(/配札/).fill('3')
    await settings.getByLabel(/デッキ数/).fill('1')
    await settings.getByLabel(/1組のジョーカー/).fill('0')
    await settings.getByLabel(/1組の札のリスト/).fill('16*4')
    await button(page, '設定を保存').click()
    await button(page, 'botを追加').click()
    await button(page, '対局開始').click()
    await expect(button(page, '引く')).toBeEnabled()
    const cards = page.locator('.card-btn')
    const saved = page.getByRole('group', { name: '控えた手' })
    await cards.first().tap()
    await button(page, '手を控える').tap()
    await expect(saved).toBeVisible()
    await cards.last().tap()
    await button(page, '数譜入力').tap()
    const notation = page.getByRole('dialog', { name: '数譜入力' })
    await expect(notation).toBeVisible()
    const mirror = await context.newPage()
    await mirror.goto(page.url())
    await button(mirror, '引く').click()
    await expect(cards).toHaveCount(4)
    await expect(notation).toBeVisible()
    await mirror.locator('.card-btn').first().click()
    await button(mirror, '出す').click()
    await expect(cards).toHaveCount(5)
    await expect(notation).toBeHidden()
    await expect(saved).toHaveCount(0)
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
  await button(page, '引く').click()
  await expect(button(page, 'ドロー済み')).toBeDisabled()
  await leave(page)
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
    await button(page, '引く').click()
    await expect(button(page, 'ドロー済み')).toBeDisabled()
    await expect(guest.getByRole('log', { name: '対局中の数譜' })).toContainText('D(?)')
    await page.reload()
    await expect(button(page, 'ドロー済み')).toBeDisabled()
    await stream.goto(page.url().replace('/room/', '/overlay/'))
    await expect(stream.getByText('場は空です')).toBeVisible()
    await expect(stream.getByRole('heading', { name: /手札/ })).toHaveCount(0)
    await expect(stream.getByRole('log')).toHaveCount(0)
    await button(page, 'パス').click()
    await expect(button(guest, '引く')).toBeEnabled()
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
    await expect(button(page, '引く')).toBeEnabled()
    release!()
    await expect(guest.getByText(/対局が始まったため退室しませんでした/)).toBeVisible()
    await button(page, 'パス').click()
    await expect(button(guest, '引く')).toBeEnabled()
    await leave(guest)
    await expect(page.getByRole('heading', { name: '対局結果' })).toBeVisible()
  } finally {
    await guest.close()
  }
})

test('A host can try a team rule and retain the draft after the intended opener leaves', async ({
  page,
  browser,
}) => {
  const guest = await browser.newPage()
  try {
    const settings = await room(page)
    await button(page, '設定を保存').click()
    await guest.goto(page.url())
    await button(guest, '参加する').click()
    await expect(button(guest, '準備完了')).toBeVisible()
    await expect(page.getByRole('heading', { name: /参加者.*2人/ })).toBeVisible()
    await button(page, '設定を変更').click()
    await settings.getByLabel('先手').selectOption({ index: 2 })
    await settings.getByLabel('部屋名').fill('ハンデありの団体戦')
    for (const label of ['2対2のチーム戦', 'ハンデ戦'])
      await settings.getByLabel('ルールを追加').selectOption({ label })
    await button(page, '定員を4人に合わせる').click()
    await button(page, '保存前に試す').click()
    await expect(settings.getByRole('combobox', { name: '人数' })).toHaveValue('4')
    await settings.getByRole('combobox', { name: '先手' }).selectOption({ index: 1 })
    await settings.getByRole('spinbutton', { name: '配札番号' }).fill('1729')
    await button(page, '開始する').click()
    await expect(button(page, '札と式を編集')).toBeVisible()
    await settings.getByRole('combobox', { name: 'botの強さ' }).selectOption('2')
    await button(page, '編集に戻る').click()
    await button(page, '保存前に試す').click()
    await button(page, '前の配札条件で開始').click()
    await expect(page.getByText('席1の手札', { exact: true })).toBeVisible()
    await expect(settings.getByRole('combobox', { name: 'botの強さ' })).toHaveValue('2')
    await button(page, '配札の設定').click()
    await expect(settings.getByRole('spinbutton', { name: '配札番号' })).toHaveValue('1729')
    await button(guest, '退室').click()
    await button(page, '編集に戻る').click()
    await button(page, '入力を残して席を更新').click()
    await expect(settings.getByText(/先手に指定した人が退室/)).toBeVisible()
    await expect(settings.getByLabel('部屋名')).toHaveValue('ハンデありの団体戦')
    await button(page, '設定を保存').click()
    await expect(page.getByText('配札＋2枚')).toBeVisible()
    await button(page, '退室').click()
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

test('Jokers can form a complete factorization, replay and share the result', async ({ page }) => {
  const config = await room(page)
  await config.getByText('ルールの詳細').click()
  await config.getByLabel(/配札/).fill('3')
  await config.getByLabel(/1組の札のリスト/).fill('6*X')
  await button(page, '設定を保存').click()
  await expect(config).toBeHidden()
  await button(page, 'botを追加').click()
  await button(page, '対局開始').click()
  const cards = page.getByRole('button', { name: 'ジョーカー', pressed: false })
  await expect(cards).toHaveCount(3)
  await cards.first().click()
  await button(page, '分解する').click()
  await cards.first().click()
  await button(page, '×').click()
  await cards.first().click()
  await page.getByLabel('1枚目のX').selectOption({ label: '6' })
  await page.getByLabel('2枚目のX').selectOption({ label: '2' })
  await page.getByLabel('3枚目のX').selectOption({ label: '3' })
  await button(page, '出す').click()
  await expect(page.getByRole('heading', { name: '対局結果' })).toBeVisible()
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
  await page.getByText('プレイヤーや手の種類で探す').click()
  await page.getByLabel('手の種類').selectOption('factor')
  await page.getByLabel('数や数譜で絞り込み').fill('６＝２×３')
  await noOverflow(page)
  await page.getByLabel('該当する手の直前へ移動').selectOption('0')
  await expect(button(page, '1手進む')).toBeEnabled()
  await noOverflow(page)
})

test('A bot acts after a pass and the hand remains playable', async ({ page }) => {
  await page.goto('/#/play')
  await button(page, '入門botと対局').click()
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
  await button(page, 'ルールへ').click()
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
  await page.getByRole('link', { name: 'ロビーで見る' }).click()
  await button(page, 'テンプレート 1件').click()
  await expect(page.getByText('練習用', { exact: true })).toBeVisible()
  await noOverflow(page)
  await button(page, 'botとすぐ対局').click()
  await expect(button(page, '引く')).toBeEnabled()
  await expect(page).not.toHaveURL(first)
  await expect(page.getByText('初級bot 1', { exact: true })).toBeVisible()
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
  await button(page, '引く').click()
  await expect(button(page, 'ドロー済み')).toBeDisabled()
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
    await expect(button(guest, 'ドロー済み')).toBeDisabled()
    await expect(guest.locator('.card-btn')).toHaveCount(12)
    await expect(guest.getByRole('group', { name: /公開手札/ })).toHaveCount(0)
    await expect(guest.getByText('1手後から指し直し')).toBeVisible()
    await noOverflow(guest)
    await guest.reload()
    await expect(button(guest, 'ドロー済み')).toBeDisabled()
    await leave(guest)
    await guest.getByRole('link', { name: '局後検討' }).click()
    await expect(guest.getByLabel('手数を指定')).toHaveValue('1')
    await expect(guest.getByText('ここから指し直し')).toBeVisible()
    await expect(step).toHaveValue('1')
  } finally {
    await guest.close()
  }
})

test('A rated game identifies the bot in the waiting room, on the table, and at the finish', async ({
  page,
}) => {
  const handle = 'botgame' + randomUUID().replaceAll('-', '').slice(0, 8)
  await page.goto('/#/user/register')
  await page.getByLabel('表示名', { exact: true }).fill(handle)
  await page.getByLabel('ユーザーID', { exact: true }).fill(handle)
  await page.getByLabel('メールアドレス', { exact: true }).fill(handle + '@example.invalid')
  await page.getByLabel('パスワード', { exact: true }).fill(randomUUID())
  await button(page, '登録する').click()
  await expect(page).toHaveURL(/#\/user$/)
  const settings = await room(page)
  await settings.getByLabel('レート戦').check()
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

test('A bot can transfer one card when the client projection permits that custom action', async ({
  page,
}) => {
  await page.goto('/#/play')
  await button(page, '部屋を作る').click()
  await button(page, 'botを追加').click()
  await button(page, '設定を変更').click()
  const settings = page.getByRole('dialog')
  await settings.getByLabel('先手').selectOption({ index: 2 })
  await settings.getByText('ルールの詳細').click()
  await settings.getByLabel(/配札/).fill('2')
  await settings.getByLabel(/デッキ数/).fill('1')
  await settings.getByLabel(/1組のジョーカー/).fill('0')
  await settings.getByLabel(/1組の札のリスト/).fill('4*4')
  await settings.getByLabel('ルールを追加').selectOption({ label: '1枚渡す・捨てる' })
  await button(page, '設定を保存').click()
  await button(page, '対局開始').click()
  await expect(page.getByRole('log', { name: '対局中の数譜' })).toContainText(
    /(次の人|1席（.+?）)に渡す/,
  )
  await expect(page.locator('.card-btn')).toHaveCount(3)
  await expect(button(page, 'パス')).toBeEnabled()
  await leave(page)
})

test('Personal chat, drag, timer, vibration and replay preferences survive reload', async ({
  page,
  browser,
}) => {
  await page.addInitScript(() => {
    localStorage.setItem(
      'qk.prefs',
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
  await settings.getByText('ルールの詳細').click()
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
    await button(page, '引く').click()
    await expect(button(page, 'ドロー済み')).toBeDisabled()
    await page.reload()
    await expect(button(page, 'ドロー済み')).toBeDisabled()
    await expect(page.getByRole('log', { name: 'チャットの履歴' })).toBeVisible()
    expect(await pulses()).toBe(1)
    await page.locator('.card-btn').first().click()
    await button(page, '出す').click()
    await expect.poll(pulses).toBe(2)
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
  await settings.getByLabel(/定員/).fill('2')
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
    await expect(button(page, '引く')).toHaveCount(0)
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
    await button(page, '初級bot 1の強さを変更').click()
    await page.getByLabel('初級bot 1の次の強さ').selectOption({ label: '中級' })
    await noOverflow(page)
    await button(page, '変更する').click()
    await expect(other.getByText('中級bot 1', { exact: true })).toBeVisible()
    await expect(other.getByText('第2局')).toBeVisible()
    await expect(other.getByText('通算1勝')).toBeVisible()
    await page.getByText(/^先手を選ぶ/).click()
    await button(page, '前局の1位').click()
    await noOverflow(page)
    await button(page, '先手を変更').click()
    await expect(other.getByRole('listitem').filter({ hasText: '中級bot 1' })).toContainText('先手')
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
  await config.getByText('ルールの詳細').click()
  await config.getByLabel(/オープン戦/).check()
  await button(page, '設定を保存').click()
  await expect(config).toBeHidden()
  await expect(page.getByText(/対局中は全員の手札/)).toBeVisible()
  await page.getByText('観戦・配信リンク').click()
  const stream = page.getByRole('link', { name: '配信用画面を開く' })
  const original = new URL((await stream.getAttribute('href'))!, page.url()).href
  await page.getByLabel('名前とアイコンを伏せる').check()
  await page.getByLabel('オープン戦の手札を隠す').check()
  await page.getByLabel('配信に載せる数譜').selectOption('3')
  const masked = new URL((await stream.getAttribute('href'))!, page.url()).href
  expect(masked).toBe(original + '/~nh3')
  await button(page, 'botを追加').click()
  const overlay = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    await overlay.goto(masked)
    await expect(overlay.getByText('開始待ち')).toBeVisible()
    await button(page, '対局開始').click()
    await expect(page.locator('span.tag').filter({ hasText: '手札公開' })).toBeVisible()
    await expect(page.getByRole('group', { name: /の公開手札/ })).toHaveCount(1)
    await page.getByText('観戦・配信リンク').click()
    await expect(page.getByLabel('名前とアイコンを伏せる')).toBeChecked()
    await expect(page.getByLabel('オープン戦の手札を隠す')).toBeChecked()
    await expect(page.getByLabel('配信に載せる数譜')).toHaveValue('3')
    expect(new URL((await stream.getAttribute('href'))!, page.url()).href).toBe(masked)
    await expect(overlay.getByText('対局者1の手番')).toBeVisible()
    await expect(overlay.getByRole('group', { name: /の公開手札/ })).toHaveCount(0)
    await button(page, '引く').click()
    await expect(overlay.getByRole('log')).toContainText('1枚ドロー')
    await expect(overlay.locator('body')).not.toContainText('ゲスト')
    await button(page, '並べ替え').click()
    await button(page, '新しい札を前へ').click()
    await expect(page.locator('.card-btn').first()).toContainText('引')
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
  await settings.getByText('ルールの詳細').click()
  await settings.getByLabel(/配札/).fill('1')
  await settings.getByLabel(/デッキ数/).fill('1')
  await settings.getByLabel(/1組のジョーカー/).fill('0')
  await settings.getByLabel(/1組の札のリスト/).fill('3*4')
  await button(page, '設定を保存').click()
  await expect(settings).toBeHidden()
  await button(page, 'botを追加').click()
  await button(page, 'botを追加').click()
  await expect(page.getByText('初級bot 2', { exact: true })).toBeVisible()
  await button(page, '対局開始').click()
  page.once('dialog', (dialog) => dialog.accept())
  await button(page, '途中退出').click()
  await expect(button(page, '対局を再開')).toBeVisible({ timeout: 20000 })
  await expect(page.getByText('5手', { exact: true })).toBeVisible()
  await page.reload()
  await expect(button(page, '対局を再開')).toBeVisible()
  await button(page, '対局を再開').click()
  await expect(button(page, '対局を再開')).toHaveCount(0)
  await expect(page.getByText('9手', { exact: true })).toBeVisible({ timeout: 20000 })
  await expect(button(page, '対局を再開')).toBeVisible()
})

test('A bot-only exchange loop pauses after two laps', async ({ page }) => {
  const settings = await room(page)
  await settings.getByText('ルールの詳細').click()
  await settings.getByLabel(/配札/).fill('2')
  await settings.getByLabel(/デッキ数/).fill('1')
  await settings.getByLabel(/1組のジョーカー/).fill('0')
  await settings.getByLabel(/1組の札のリスト/).fill('6*4')
  await settings.getByLabel('ルールを追加').selectOption({ label: '1枚渡す・捨てる' })
  await button(page, '設定を保存').click()
  await expect(settings).toBeHidden()
  await button(page, 'botを追加').click()
  await button(page, 'botを追加').click()
  await button(page, '対局開始').click()
  page.once('dialog', (dialog) => dialog.accept())
  await button(page, '途中退出').click()
  await expect(button(page, '対局を再開')).toBeVisible({ timeout: 25000 })
  await expect(page.getByText('9手', { exact: true })).toBeVisible()
  const log = page.getByRole('log', { name: '対局中の数譜' })
  await expect(log.getByText(/^(次の人|[23]席（.+?）)に渡す$/)).toHaveCount(4)
  await expect(log.getByText('パス', { exact: true })).toHaveCount(4)
})

test('A shared AssemblyScript rule adds single-card actions to a live game', async ({
  page,
  browser,
}) => {
  const name = '札の移動' + Date.now()
  await page.goto('/#/rules')
  await button(page, 'ルール').click()
  await button(page, 'AssemblyScriptで書く').click()
  await page.getByLabel('ひな形').selectOption({ label: '1枚渡す・捨てる' })
  await page.getByLabel('ルール名', { exact: true }).fill(name)
  await button(page, 'ビルドして判定').click()
  await button(page, '公開する').click({ timeout: 25000 })
  const rule = page.locator('article').filter({ hasText: name })
  await expect(rule).toBeVisible()
  await button(page, 'プリセット').click()
  await expect(rule).toHaveCount(0)
  await button(page, 'ルール').click()
  await rule.getByRole('button', { name: 'ルールを開く' }).click()
  await expect(page.getByLabel('ルール名', { exact: true })).toHaveValue(name)
  await button(page, 'ルール一覧へ戻る').click()
  const host = await page.context().newPage()
  const other = await browser.newPage({ viewport: { width: 360, height: 780 } })
  try {
    const config = await room(host)
    const shared = config.getByLabel('共有プリセット')
    const id = await shared.getByRole('option', { name: new RegExp(name) }).getAttribute('value')
    await shared.selectOption(id!)
    await expect(config.getByLabel('次の席に1枚渡せる')).toBeChecked()
    await button(host, '設定を保存').click()
    await expect(config).toBeHidden()
    await other.goto(host.url())
    await other.getByLabel('ゲスト名').fill('対戦相手')
    await button(other, '参加する').click()
    await button(other, '準備完了').click()
    await button(host, '対局開始').click()
    await expect(button(host, '捨てる')).toBeDisabled()
    await expect(host.locator('.card-btn')).toHaveCount(11)
    await host.locator('.card-btn').first().click()
    await button(host, '対戦相手に渡す').click()
    await expect(host.locator('.card-btn')).toHaveCount(10)
    await expect(other.locator('.card-btn')).toHaveCount(12)
    await expect(button(host, '捨てる')).toHaveCount(0)
    await button(host, 'パス').click()
    await button(other, '引く').click()
    await expect(other.locator('.card-btn')).toHaveCount(13)
    await other.locator('.card-btn').first().click()
    await button(other, '捨てる').click()
    await expect(other.locator('.card-btn')).toHaveCount(12)
    await expect(button(other, 'ドロー済み')).toBeDisabled()
    await expect(button(other, 'パス')).toBeEnabled()
    await noOverflow(other)
    await leave(other)
  } finally {
    await other.close()
    await host.close()
    await rule.getByText('その他の操作').click()
    await rule.getByRole('button', { name: '削除', exact: true }).click()
    await rule.getByRole('button', { name: '削除を確定' }).click()
    await expect(rule).toHaveCount(0)
  }
})

test('Practice hints are editable, score input stays a preview, and the 57 cut keeps the turn', async ({
  page,
}) => {
  await page.goto('/#/learn/editor')
  await page.getByLabel('自分の手札').fill('573')
  await page.getByLabel('CPUの手札').fill('K')
  await button(page, 'この局面から指す').click()
  await button(page, '候補を見る').click()
  await button(page, '57').click()
  await expect(button(page, '出す')).toBeEnabled()
  await button(page, '選択を解除').click()
  await button(page, '数譜入力').click()
  await page.getByLabel('札の並び').fill('55')
  await button(page, '札を選択').click()
  await expect(page.getByRole('alert')).toContainText('足りません')
  await page.getByLabel('札の並び').fill('５７')
  await page.getByLabel('数字で入力').check()
  await expect(page.getByLabel('札の並び')).toHaveValue('5 7')
  await page.getByLabel('札の並び').fill('57')
  await page.getByLabel('札の並び').press('ArrowLeft')
  await button(page, '区切り').click()
  await expect(page.getByLabel('札の並び')).toHaveValue('5 7')
  await button(page, '札を選択').click()
  await button(page, '出す').click()
  await expect(page.getByRole('log', { name: '対局中の数譜' })).toContainText('場流し')
  await expect(button(page, 'パス')).toBeEnabled()
  await page.keyboard.press('3')
  await button(page, '出す').click()
  await expect(page.getByRole('heading', { name: '練習で出した数' })).toBeVisible()
  await page.getByRole('link', { name: '局後検討' }).click()
  await expect(page.getByRole('heading', { name: 'この局面の候補' })).toBeVisible()
  const predict = page.getByLabel('次の手を隠して考える')
  await predict.check()
  await expect(page.getByRole('heading', { name: '全員の手札' })).toHaveCount(0)
  await expect(page.getByRole('heading', { name: '推定勝率' })).toHaveCount(0)
  await expect(page.getByRole('log')).toHaveCount(0)
  await button(page, '次の手と候補を見る').click()
  await page.locator('summary').filter({ hasText: '57' }).first().click()
  await expect(button(page, '数の性質を見る')).toBeVisible()
  await button(page, '1手進む').click()
  await expect(button(page, '次の手と候補を見る')).toBeEnabled()
  await predict.uncheck()
  await expect(page.getByRole('heading', { name: '推定勝率' })).toBeVisible()
  await page.setViewportSize({ width: 360, height: 780 })
  await noOverflow(page)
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
  await page.evaluate(() => window.scrollTo(0, 0))
  await expect(button(page, '出す')).toBeInViewport({ ratio: 1 })
  await cards.first().focus()
  await page.keyboard.press('End')
  await expect(cards.last()).toBeFocused()
  await page.keyboard.press('Enter')
  await page.keyboard.press('Home')
  await page.keyboard.press('Space')
  await expect(page.locator('.card-btn[aria-pressed=true]')).toHaveCount(2)
  const expression = page.locator('.preview .scroll')
  const text = await expression.innerText()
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
  await expect(expression).toHaveText(text)
  await expect(page.getByLabel('手札の順序')).toHaveValue('manual')
  const arranged = await handLabels(page)
  await button(page, '引く').click()
  await expect(cards).toHaveCount(12)
  expect((await handLabels(page)).slice(0, 11)).toEqual(arranged)
  await expect(expression).toHaveText(text)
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
  await expect(expression).toHaveText(text)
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

test('Provisional hands can be restored and edited without submission or persistence', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 780 })
  const config = await room(page)
  await config.getByText('ルールの詳細').click()
  await config.getByLabel(/配札/).fill('3')
  await config.getByLabel(/1組の札のリスト/).fill('8*X')
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await button(page, '対局開始').click()
  const expression = page.locator('.preview .scroll')
  const notation = page.getByRole('textbox', { name: '札の並び' })
  await button(page, '数譜入力').click()
  await notation.fill('XXX')
  const popup = page.getByRole('dialog', { name: '数譜入力' })
  await expect(popup.getByLabel('1枚目のX').locator('option[value="0"]')).toBeDisabled()
  await popup.getByLabel('2枚目のX').selectOption('0')
  await expect(notation).toHaveValue('XXX|X=?|X=0')
  await popup.getByLabel('2枚目のX').selectOption('')
  await expect(notation).toHaveValue('XXX')
  await button(page, '札を選択').click()
  await button(page, '札と式を編集').click()
  const editor = page.getByRole('dialog', { name: '札と式を編集' })
  await expect(button(page, '0を宣言')).toBeDisabled()
  await button(page, '6を宣言').click()
  await expect(editor).toContainText('2枚目のXを宣言')
  await page.keyboard.press('v')
  await page.keyboard.press('2')
  await page.keyboard.press('3')
  await button(page, '次のXへ').click()
  await editor.getByRole('button', { name: '=', exact: true }).click()
  await editor.getByRole('button', { name: '×', exact: true }).click()
  await button(page, '指数ごと前の因数と交換').click()
  await expect(editor).toContainText('6 = 3 × 2')
  await button(page, '指数ごと次の因数と交換').click()
  await button(page, '編集を戻す').click()
  await button(page, '編集をやり直す').click()
  await button(page, '選択に反映').click()
  await expect(expression).toContainText('6 = 2 × 3')
  await button(page, '式を外す').click()
  await button(page, '1つ戻す').click()
  await expect(expression).toContainText('6 = 2 × 3')
  await button(page, '選択をやり直す').click()
  await expect(expression).toHaveText('X')
  await page.keyboard.press('Control+z')
  await expect(expression).toContainText('6 = 2 × 3')
  await button(page, '手を控える').click()
  await expect(button(page, '出す')).toBeDisabled()
  await page.locator('.card-btn').first().click()
  await button(page, '手を控える').click()
  const saved = page.getByRole('group', { name: '控えた手' })
  await expect(saved).toContainText('控え 2/3')
  await button(page, '引く').click()
  await expect(button(page, 'ドロー済み')).toBeDisabled()
  await saved.getByRole('button', { name: /控え1を選択/ }).click()
  await expect(expression).toContainText('6 = 2 × 3')
  await expect(button(page, '手を控える')).toBeDisabled()
  await expect(page.getByLabel('2枚目のX')).toHaveValue('2')
  await button(page, '数譜入力').click()
  await expect(notation).toHaveValue('X=X*X|X=6|X=2|X=3')
  await notation.fill('X = X^X|X=8|X=2')
  await expect(popup.getByLabel('3枚目のX').locator('option[value="0"]')).toBeDisabled()
  await popup.getByLabel('3枚目のX').selectOption('3')
  await expect(notation).toHaveValue('X = X^X|X=8|X=2|X=3')
  await noOverflow(page)
  await button(page, '札を選択').click()
  await expect(expression.locator('sup')).toHaveText('3')
  await button(page, '手を控える').click()
  await expect(saved).toContainText('控え 3/3')
  await saved.getByRole('button', { name: /控え1を選択/ }).click()
  await expect(expression).toContainText('6 = 2 × 3')
  await button(page, '控え2を削除').click()
  await expect(saved).toContainText('控え 2/3')
  await button(page, '選択を解除').click()
  await expect(saved).toContainText('控え以外1枚')
  await button(page, '並べ替え').click()
  await button(page, '控えを後ろへ').click()
  await button(page, '完了').click()
  await page.keyboard.press('x')
  await expect(page.locator('.card-btn').first()).toHaveAttribute('aria-pressed', 'true')
  await button(page, '出す').click()
  await expect(button(page, '引く')).toBeEnabled()
  await expect(saved).toContainText('控え 2/3')
  await expect(button(page, '1つ戻す')).toBeDisabled()
  await page.keyboard.press('Shift+b')
  await expect(expression).toContainText('6 = 2 × 3')
  await expect(page.getByLabel('2枚目のX')).toHaveValue('2')
  await noOverflow(page)
  await page.reload()
  await expect(button(page, '引く')).toBeEnabled()
  await expect(saved).toHaveCount(0)
  await expect(button(page, '出す')).toBeDisabled()
  await leave(page)
})

test('Review jumps to the decision before a filtered move and retains a masked URL', async ({
  page,
  browser,
}) => {
  const config = await room(page)
  await config.getByText('ルールの詳細').click()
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
    await button(page, '引く').click()
    await expect(button(page, 'ドロー済み')).toBeDisabled()
    await expect(button(page, '1手目の札を見る')).toBeVisible()
    await expect(button(other, '1手目の札を見る')).toHaveCount(0)
    await button(page, 'パス').click()
    await other.locator('.card-btn').first().click()
    await button(other, '出す').click()
    await expect(other.locator('.card-btn')).toHaveCount(2)
    await expect(button(other, 'パス')).toBeEnabled()
    await expect(other.getByText('場は空です')).toBeVisible()
    await expect(button(page, 'パス')).toBeDisabled()
    await button(other, '数譜入力').click()
    await other.getByLabel('札の並び').fill('XX|X=4|X=4')
    await button(other, '札を選択').click()
    await button(other, '出す').click()
    await expect(page.getByRole('log', { name: '対局中の数譜' })).toContainText('誤宣言')
    await leave(page)
    await expect(other.getByRole('link', { name: '4手目を検討' })).toHaveAttribute('href', /\/3$/)
    await page.getByRole('link', { name: '局後検討' }).click()
    const search = page.getByText('プレイヤーや手の種類で探す')
    await search.click()
    await page.getByLabel('操作した人').selectOption('1')
    await page.getByLabel('手の種類').selectOption('play')
    await button(page, '次の該当手').click()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/2$/)
    await button(page, '次の該当手').click()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/3$/)
    await expect(page.getByText('場は空です')).toBeVisible()
    await expect(button(page, '次の該当手')).toBeDisabled()
    await button(page, '前の該当手').click()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/2$/)
    const graph = page.getByLabel('勝率グラフで局面を選択')
    await page.setViewportSize({ width: 360, height: 780 })
    await button(page, '最後へ').click()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/5$/)
    await expect(page.getByRole('log').locator('[aria-current="step"]')).toHaveCount(1)
    await button(page, '最初へ').click()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/0$/)
    await graph.fill('1')
    await expect(page.getByLabel('手数を指定')).toHaveValue('1')
    await page.getByLabel('次の手を隠して考える').check()
    await expect(page).toHaveURL(/\/replay\/[a-f0-9]+\/1\/hand$/)
    await expect(search).toHaveCount(0)
    await expect(graph).toHaveCount(0)
    await page.setViewportSize({ width: 360, height: 780 })
    await page.reload()
    await expect(page.getByLabel('手数を指定')).toHaveValue('1')
    await expect(page.getByRole('heading', { name: '手番の人の手札' })).toBeVisible()
    await button(page, '指し直しへ').click()
    await expect(button(page, 'そのまま指す')).toBeInViewport()
    await noOverflow(page)
  } finally {
    await other.close()
  }
})
