import { test, expect, type Locator, type Page } from '@playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const selection = (code: Locator) => code.evaluate((el: HTMLTextAreaElement) => el.selectionStart)

test('TOML syntax feedback is local, navigable and follows undo', async ({ page }) => {
  const builds: string[] = []
  page.on('websocket', (socket) =>
    socket.on('framesent', ({ payload }) => {
      if (JSON.parse(String(payload)).op === 'rules.build') builds.push(String(payload))
    }),
  )
  await page.goto('/#/rules/compose/standard')
  await button(page, 'コード').click()
  const code = page.getByLabel('プリセットのTOML')
  const original = await code.inputValue()
  expect(await selection(code)).toBe(0)
  const paint = page.locator('.paint')
  await expect(paint.locator('.keyword').first()).toHaveText('name')
  await expect(paint.locator('.string').first()).toContainText('素数大富豪')
  const invalid = 'name = "テスト"\nhandSize = ?'
  await code.fill(invalid)
  await expect(code).toHaveAttribute('aria-invalid', 'true')
  await expect(page.locator('.numbers .problem')).toHaveText('2')
  await expect(paint.locator('.invalid')).toHaveText('?')
  await button(page, '2行12列').press('Enter')
  await expect(code).toBeFocused()
  expect(await selection(code)).toBe(invalid.indexOf('?'))
  await button(page, 'ビルドを確認').click()
  await expect(code).toBeFocused()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await button(page, '編集を元に戻す').click()
  await expect(code).toHaveValue(original)
  await expect(code).toHaveAttribute('aria-invalid', 'false')
  await expect(page.locator('.issues')).toHaveCount(0)
  expect(builds).toEqual([])
})

test('rule help follows nested calls, local and shared functions and ignores comments', async ({
  page,
}) => {
  await page.goto('/#/rules/compose/standard')
  await button(page, 'コード').click()
  await page.getByLabel('編集するファイル').selectOption('cut')
  const code = page.getByLabel('AssemblyScript', { exact: true })
  const help = page.getByRole('status', { name: 'シグネチャヘルプ' })
  await code.fill('export function onPlay(): void {\n  gcd(')
  await expect(help.locator('strong')).toHaveText('a: BigInt')
  await code.pressSequentially('BigInt.fromString(')
  await expect(help.locator('strong')).toHaveText('s: string')
  await code.pressSequentially('"1,2"), ')
  await expect(help).toHaveText('gcd(a: BigInt, b: BigInt): BigInt')
  await expect(help.locator('strong')).toHaveText('b: BigInt')
  await code.pressSequentially('n)')
  await expect(help.locator('code')).toHaveCount(0)
  await expect(code).toHaveAttribute('aria-invalid', 'true')
  await code.pressSequentially('}')
  await expect(code).toHaveAttribute('aria-invalid', 'false')
  await code.fill('function custom(s: string, n: i32 = 0): void {}\ncustom("a,b", ')
  await expect(help.locator('strong')).toHaveText('n: i32 = 0')
  await code.fill('Draw(')
  await expect(help).toHaveText('Draw(n: i32): i32')
  await code.fill('params.int(')
  await expect(help).toHaveText('params.int(key: string): i32')
  await code.fill('action.cards[0].move(')
  await expect(help).toHaveText('action.cards[0].move(dest: Destination): void')
  await code.fill('// reject(')
  await expect(help.locator('code')).toHaveCount(0)
  await code.fill('const text = "gcd(1,"')
  await code.press('ArrowLeft')
  await expect(help.locator('code')).toHaveCount(0)
  await code.press('Home')
  await code.press('Tab')
  await expect(code).toHaveValue(/^  const/)
  await code.fill('first()\nsecond()')
  await code.press('Control+a')
  await code.press('Tab')
  await expect(code).toHaveValue('  first()\n  second()')
  await code.press('Shift+Tab')
  await expect(code).not.toBeFocused()
})

test('compiler errors select the original rule and line, even when a different file is open', async ({
  page,
}) => {
  await page.goto('/#/rules/compose/standard')
  await button(page, 'コード').click()
  const file = page.getByLabel('編集するファイル')
  await file.selectOption('cut')
  const code = page.getByLabel('AssemblyScript', { exact: true })
  const invalid = 'export function onPlay(): void {\n  place(1)\n  typo()\n}'
  await code.fill(invalid)
  await file.selectOption('stock')
  await button(page, 'ビルドを確認').click()
  await expect(page.getByRole('alert')).toContainText('TS2322', { timeout: 20000 })
  await expect(file).toHaveValue('cut')
  await expect(code).toBeFocused()
  expect(await selection(code)).toBe(invalid.indexOf('1'))
  await expect(page.locator('.paint .invalid')).toHaveText(['1', 'typo'])
  await button(page, 'cut.ts 3行3列').click()
  expect(await selection(code)).toBe(invalid.indexOf('typo'))
  await code.fill('export function onPlay(): void {}')
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(code).toHaveAttribute('aria-invalid', 'false')
})

test('bot SDK help includes callbacks and defaults, and build errors clear on edit', async ({
  page,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({
        theme: 'dark',
        textSize: 140,
        cardSize: 140,
        accent: '#ffa123',
      }),
    ),
  )
  await page.goto('/#/bots/classic')
  const code = page.getByLabel('botのAssemblyScript')
  const help = page.getByRole('status', { name: 'シグネチャヘルプ' })
  await code.fill('import { submit as send } from "./sdk"\nsend(')
  await expect(help.locator('strong')).toHaveText('json: string')
  await code.fill('sampleWith(digit(0, 1), 2, ')
  await expect(help.locator('strong')).toHaveText('evaluate: (index: i32) => i32')
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 850 })
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
    ).toBeTruthy()
  }
  await code.fill('compareTrials(level, seed, true)')
  await code.press('ArrowLeft')
  await expect(help.locator('strong')).toHaveText('checkFirst: bool = false')
  await page.setViewportSize({ width: 360, height: 820 })
  const invalid =
    'import { sampleWith } from "./sdk"\nexport function choose(level: i32, seed: i32): i32 {\n  return sampleWith(0, 1, missing)\n}'
  await code.fill(invalid)
  await code.evaluate((el: HTMLTextAreaElement) => {
    const pos = el.value.indexOf('missing')
    el.setSelectionRange(pos, pos)
  })
  await expect(help.locator('strong')).toHaveText('evaluate: (index: i32) => i32')
  await button(page, 'ビルドする').click()
  await expect(page.getByRole('alert')).toContainText('TS2304', { timeout: 20000 })
  await expect(code).toBeFocused()
  expect(await selection(code)).toBe(invalid.indexOf('missing'))
  await code.fill(invalid.replace('sampleWith(0, 1, missing)', '0'))
  await expect(code).toHaveAttribute('aria-invalid', 'false')
  await expect(page.getByRole('alert')).toHaveCount(0)
  await code.press('Escape')
  await code.press('Tab')
  await expect(code).not.toBeFocused()
})

test('the highlighted viewport tracks both scroll axes and treats source as plain text', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 820 })
  await page.goto('/#/bots')
  const code = page.getByLabel('botのAssemblyScript')
  const lines = Array.from({ length: 100 }, (_, i) => `// ${i + 1}行目のコメント`)
  lines.push('const longLine = "<img src=x onerror=alert(1)>"' + ' '.repeat(100))
  await code.fill(lines.join('\n'))
  await code.evaluate((el) => {
    el.scrollTop = el.scrollHeight
    el.scrollLeft = 120
  })
  const paint = page.locator('.paint')
  await expect(paint.locator('.keyword').last()).toHaveText('const')
  await expect(paint.locator('img')).toHaveCount(0)
  await expect(paint.locator('pre')).toHaveCSS('transform', /-120,/)
  const line = page.locator('.numbers .current')
  await expect(line).toHaveText('101')
  const text = await paint.locator('.keyword').last().boundingBox()
  const number = await line.boundingBox()
  expect(Math.abs(text!.y - number!.y)).toBeLessThan(8)
  await code.press('Control+Home')
  await expect(paint.locator('.comment').first()).toHaveText(lines[0])
  await expect(line).toHaveText('1')
})

test('trial build diagnostics open the correct bot, including the comparison dialog', async ({
  page,
}) => {
  await page.goto('/#/rules/compose/minimal')
  const invalid = 'export function choose(level: i32, seed: i32): i32 { return typo() }'
  await page.getByText('botを作る・公開する').click()
  const bot = page.getByLabel('botのAssemblyScript')
  await bot.fill(invalid)
  await page.getByText('botを作る・公開する').click()
  await button(page, '試し対局を始める').click()
  await expect(bot).toBeFocused({ timeout: 20000 })
  await expect(bot).toHaveAttribute('aria-invalid', 'true')
  await bot.fill(invalid.replace('typo()', '0'))
  await button(page, '席とbotを設定').click()
  await button(page, '2人で新旧を比較').click()
  await page.getByText('コードを確認・貼り付け').click()
  const reference = page.getByLabel('比較用botのコード')
  await reference.fill(invalid)
  await button(page, '設定を終える').click()
  await button(page, '試し対局を始める').click()
  await expect(reference).toBeFocused({ timeout: 20000 })
  await expect(page.getByRole('dialog').getByRole('alert')).toContainText('TS2304')
  expect(await selection(reference)).toBe(invalid.indexOf('typo'))
  await expect(bot).toHaveAttribute('aria-invalid', 'false')
})
