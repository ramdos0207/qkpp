import { test, expect, type Page } from './fixtures'
import { readFile } from 'node:fs/promises'

const controls = (page: Page) => (name: string) => page.getByRole('button', { name, exact: true })

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({
        theme: 'dark',
        textSize: 140,
        cardSize: 140,
        accent: '#8de899',
        fourColor: true,
      }),
    )
  })
})

async function checkSize(page: Page) {
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 860 })
    expect(
      await page.evaluate(() => {
        const box = document.querySelector('dialog[open]') ?? document.documentElement
        return (
          box.scrollWidth <= box.clientWidth && document.documentElement.scrollWidth <= innerWidth
        )
      }),
    ).toBeTruthy()
  }
}

test('a human between bots sees their own hand and can pause or undo a bot move', async ({
  page,
}) => {
  const button = controls(page)
  await page.goto('/#/rules/compose/minimal')
  await button('席とbotを設定').focus()
  await page.keyboard.press('Enter')
  await button('全席をbotに').click()
  await page.getByLabel('席2の担当').selectOption('human')
  await page.getByLabel('席3の強さ').selectOption({ label: '達人' })
  await checkSize(page)
  await button('設定を終える').click()
  await expect(button('botで連戦する')).toHaveCount(0)
  await button('試し対局を始める').click()
  await expect(page.getByText('席2の手番')).toBeVisible({ timeout: 25000 })
  await expect(page.getByRole('combobox', { name: '視点' })).toHaveValue('1')
  await expect(page.locator('.hand button')).toHaveCount(11)
  await expect(page.getByText(/席3\s+編集中・達人/)).toBeVisible()
  const fuel = page.getByRole('region', { name: 'fuel使用率' })
  const summary = fuel.locator('summary')
  await expect(summary).toContainText(/席1のbot.*%.*ルール.*%.*関数1回の最大.*%.*画面表示.*%/s)
  await summary.press('Enter')
  await expect(fuel.getByText(/24000000 fuel/)).toBeVisible()
  await expect(fuel.getByText(/2000000 fuel/)).toBeVisible()
  await expect(fuel.getByText(/消費が最大の関数/).first()).toBeVisible()
  await checkSize(page)
  await summary.press('Enter')
  await page.locator('.hand button').first().click()
  await button('出す').click()
  await expect(page.getByText('終局', { exact: true })).toBeVisible()
  await button('1手戻す').click()
  await expect(page.getByText('席3の手番')).toBeVisible()
  await expect(button('botを再開')).toBeVisible()
  await expect(summary).not.toContainText('のbot')
  await button('1手進める').click()
  await expect(page.getByText('終局', { exact: true })).toBeVisible()
  await expect(summary).toContainText('席3のbot')
  await button('1手戻す').click()
  await button('botを再開').click()
  await expect(page.getByText('終局', { exact: true })).toBeVisible()
  await button('編集に戻る').click()
  await expect(button('試し対局を始める')).toBeFocused()
  await button('席とbotを設定').click()
  await expect(page.getByLabel('席2の担当')).toHaveValue('human')
})

const oneCard = `import { addCandidate, cardId } from "./sdk"
export function generate(level:i32, seed:i32):void {
  addCandidate('{"id":"play","cards":{"cards":[' + cardId(0).toString() + ']}}')
}
export function choose(level:i32, seed:i32):i32 { return 0 }`

test('series compares edited code to the original by rotating seats and exports each deal', async ({
  page,
}) => {
  const commands: string[] = []
  const unexpected: string[] = []
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => {
      const { op, data } = JSON.parse(String(payload))
      if (op === 'trial.close') commands.push(op)
      if (op !== 'trial.run') return
      const command = data.command
      commands.push(command.op)
      if ('referenceSource' in command || 'project' in command || 'sources' in command)
        unexpected.push(command.op)
    })
  })
  const button = controls(page)
  await page.goto('/#/rules/compose/minimal')
  await page.getByText('botを作る・公開する').click()
  const source = page.getByLabel('botのAssemblyScript', { exact: true })
  const original = await source.inputValue()
  await source.fill(oneCard)
  await button('席とbotを設定').click()
  await button('2人で新旧を比較').click()
  await page.getByText('コードを確認・貼り付け').click()
  const reference = page.getByLabel('比較用botのコード')
  await expect(reference).toHaveValue(original)
  await button('今の戦略を控える').click()
  await expect(reference).toHaveValue(oneCard)
  await button('元の戦略を使う').click()
  await button('設定を終える').click()
  await page.getByLabel('配札数', { exact: true }).fill('2')
  await page.getByLabel('配札番号', { exact: true }).fill('100')
  await checkSize(page)
  await button('botで連戦する').click()
  await expect(page.getByText(/完了\s+4 \/ 4局/)).toBeVisible({ timeout: 25000 })
  await expect.poll(() => commands.at(-1)).toBe('trial.close')
  expect(commands.slice(0, 2)).toEqual(['events.start', 'events.reference'])
  expect(commands.filter((op) => op === 'events.restart')).toHaveLength(3)
  expect(commands).toContain('events.bot')
  expect(unexpected).toEqual([])
  const rows = page.getByRole('table', { name: 'bot別の成績' }).locator('tbody tr')
  await expect(rows.first().locator('td')).toHaveText(['bot1 編集中・中級', '0回', '0.0%', '2.00'])
  await expect(rows.last().locator('td')).toHaveText(['bot2 比較用・中級', '4回', '100.0%', '1.00'])
  await expect(page.getByRole('heading', { name: '各局の順位と配札番号' })).toBeVisible()
  const games = page.getByText(/^配札番号10[01]・/)
  await expect(games).toHaveCount(4)
  await expect(games.last()).toBeVisible()
  await checkSize(page)
  const downloading = page.waitForEvent('download')
  await button('CSVを書き出す').click()
  const csv = await readFile(await (await downloading).path(), 'utf8')
  expect(csv.split('\r\n').slice(1)).toEqual([
    '100,1,2,終局,2,1',
    '100,2,1,終局,2,1',
    '101,1,2,終局,2,1',
    '101,2,1,終局,2,1',
  ])
  await button('編集に戻る').click()
  await expect(button('botで連戦する')).toBeFocused()
  await expect(source).toHaveValue(oneCard)
  await page.getByLabel('1局の上限手数').fill('1')
  await button('botで連戦する').click()
  await expect(page.getByText(/集計 0局・打ち切り 2局/)).toBeVisible({ timeout: 25000 })
  await expect(rows.last().locator('td')).toHaveText(['bot2 比較用・中級', '0回', '—', '—'])
})

test('fuel exhaustion identifies the bot function and keeps the last committed usage', async ({
  page,
}) => {
  const button = controls(page)
  await page.goto('/#/rules/compose/minimal')
  await page.getByText('botを作る・公開する').click()
  await page
    .getByLabel('botのAssemblyScript', { exact: true })
    .fill('export function choose(level:i32, seed:i32):i32 { while (true) {} return 0 }')
  await button('試し対局を始める').click()
  const fuel = page.getByRole('region', { name: 'fuel使用率' }).locator('summary')
  await expect(fuel).toContainText(/ルール（配札）.*%/, { timeout: 25000 })
  const before = await fuel.textContent()
  await button('botに1手任せる').click()
  await expect(page.getByRole('alert')).toContainText(/botの choose.*2400万fuel.*減らしてください/)
  await expect(fuel).toHaveText(before!)
  await expect(button('1手戻す')).toBeDisabled()
})

test('bot failures stop automatic play and a series can be cancelled', async ({ page }) => {
  const button = controls(page)
  await page.goto('/#/rules/compose/standard')
  await button('席とbotを設定').click()
  await button('2人で新旧を比較').click()
  await page.getByLabel('席1の担当').selectOption('reference')
  await page.getByLabel('比較用botのファイル').setInputFiles({
    name: 'old.ts',
    mimeType: 'text/plain',
    buffer: Buffer.from('export function choose(level:i32, seed:i32):i32 { return -1 }'),
  })
  await button('設定を終える').click()
  await button('試し対局を始める').click()
  await expect(page.getByText(/botが選べる操作がありません/)).toBeVisible({ timeout: 25000 })
  await expect(button('botを再開')).toBeEnabled()
  await expect(page.locator('.hand button')).toHaveCount(0)
  await button('編集に戻る').click()
  await button('botで連戦する').click()
  await expect(page.getByRole('alert')).toContainText('配札番号57・席1（bot1）・1手目', {
    timeout: 25000,
  })
  await button('編集に戻る').click()
  await button('席とbotを設定').click()
  await button('全席をbotに').click()
  await button('設定を終える').click()
  await page.getByLabel('配札数', { exact: true }).fill('501')
  await expect(button('botで連戦する')).toBeDisabled()
  await page.getByLabel('配札数', { exact: true }).fill('500')
  await button('botで連戦する').click()
  await button('連戦を止める').click()
  await expect(page.getByText(/中断.*1000局/)).toBeVisible()
  await button('編集に戻る').click()
  await expect(button('botで連戦する')).toBeEnabled()
})

test('a published version supplies only the opponent strategy', async ({ page }) => {
  const button = controls(page)
  const history = [
    { id: 'latest', version: 2, summary: '' },
    { id: 'previous', version: 1, summary: '' },
  ]
  const entry = { ...history[0], format: 'bot', author: 'テスト', name: '比較相手' }
  const requests: string[] = []
  await page.routeWebSocket('**/api/ws', (client) => {
    const server = client.connectToServer()
    client.onMessage((frame) => {
      const request = JSON.parse(frame.toString())
      if (!['rules.list', 'rules.get'].includes(request.op)) return server.send(frame)
      requests.push(request.op)
      const previous = request.data.id === 'previous'
      const data =
        request.op === 'rules.list'
          ? [
              entry,
              {
                ...entry,
                id: 'preset',
                format: 'toml',
                history: [{ id: 'preset', version: 1, summary: '' }],
              },
            ]
          : {
              ...entry,
              ...history[previous ? 1 : 0],
              history,
              project: { bot: previous ? oneCard : '// latest' },
            }
      client.send(JSON.stringify({ id: request.id, ok: true, data }))
    })
  })
  await page.goto('/#/rules/compose/minimal')
  await button('席とbotを設定').click()
  await button('2人で新旧を比較').click()
  expect(requests).toEqual([])
  await button('公開作品から選ぶ').click()
  const list = page.getByLabel('比較する公開作品')
  await list.selectOption('latest')
  await expect(list.locator('option[value="preset"]')).toHaveCount(0)
  await button('この版の戦略を使う').click()
  await page.getByText('コードを確認・貼り付け').click()
  await expect(page.getByLabel('比較用botのコード')).toHaveValue('// latest')
  await page.getByLabel('比較する版').selectOption('previous')
  await button('この版の戦略を使う').click()
  await expect(page.getByLabel('比較用botのコード')).toHaveValue(oneCard)
  await button('設定を終える').click()
  await page.getByLabel('配札数', { exact: true }).fill('1')
  await button('botで連戦する').click()
  await expect(page.getByText(/完了\s+2 \/ 2局/)).toBeVisible({ timeout: 25000 })
  await expect(
    page.getByRole('table', { name: 'bot別の成績' }).locator('tbody tr').first(),
  ).toContainText('100.0%')
  expect(requests).toEqual(['rules.list', 'rules.get', 'rules.get', 'rules.get'])
})

test('series retries only unstarted commands and stops retrying on cancellation or exhaustion', async ({
  page,
}) => {
  const commands: object[] = []
  let reject = true
  let permanent = false
  await page.routeWebSocket('**/api/ws', (client) => {
    const server = client.connectToServer()
    client.onMessage((frame) => {
      const { op, data, id } = JSON.parse(frame.toString())
      if (op !== 'trial.run' || data.command.op !== 'events.bot') return server.send(frame)
      commands.push(data)
      if (!reject) return server.send(frame)
      client.send(
        JSON.stringify({
          id,
          ok: false,
          error: '計算が混み合っています。',
          code: permanent ? undefined : 'compute_busy',
        }),
      )
      if (commands.length === 1) reject = false
    })
  })
  const button = controls(page)
  await page.goto('/#/rules/compose/minimal')
  await button('席とbotを設定').click()
  await button('全席をbotに').click()
  await button('設定を終える').click()
  await page.getByLabel('配札数', { exact: true }).fill('1')
  await page.getByLabel('1局の上限手数').fill('1')
  await button('botで連戦する').click()
  await expect(page.getByText(/完了/).first()).toBeVisible({ timeout: 25000 })
  expect(commands.length).toBeGreaterThan(1)
  expect(commands[1]).toEqual(commands[0])
  await button('編集に戻る').click()

  reject = true
  permanent = true
  const before = commands.length
  await button('botで連戦する').click()
  await expect(page.getByRole('alert')).toContainText('計算が混み合っています。')
  expect(commands).toHaveLength(before + 1)
  await button('編集に戻る').click()

  permanent = false
  await button('botで連戦する').click()
  await expect(page.getByRole('alert')).toContainText('計算が混み合っています。')
  expect(commands).toHaveLength(before + 5)
  await button('編集に戻る').click()

  await button('botで連戦する').click()
  await expect.poll(() => commands.length, { intervals: [10] }).toBe(before + 6)
  await button('連戦を止める').click()
  await expect(page.getByText(/中断/)).toBeVisible()
  await page.waitForTimeout(350)
  expect(commands).toHaveLength(before + 6)
})
