import { readFile } from 'node:fs/promises'
import { test, expect } from '@playwright/test'

test('TOML presets compile in the worker, with per-viewer cards and undo', async ({ page }) => {
  const errors: string[] = []
  page.on('pageerror', (e) => errors.push(e.message))
  await page.goto('/#/presets')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await expect(page.getByLabel('プリセットのTOML')).toHaveValue(/素数大富豪/)
  await button('試し対局を始める').click()
  await expect(button('1枚引く')).toBeEnabled({ timeout: 25000 })
  await button('1枚引く').click()
  await expect(button('1枚引く')).toBeDisabled()
  await expect(page.getByText('ドロー済み')).toBeVisible()
  await button('パス').click()
  await expect(page.getByText('席2の手番')).toBeVisible()
  await expect(page.getByText('席1:D(?)%')).toBeVisible()
  await button('1手戻す').click()
  await expect(page.getByText('ドロー済み')).toBeVisible()
  await button('編集に戻る').click()
  await page.getByLabel('お手本').selectOption('doubt')
  await button('試し対局を始める').click()
  await expect(button('1枚伏せる')).toBeDisabled({ timeout: 25000 })
  await page.locator('.hand button').first().focus()
  await page.keyboard.press('Enter')
  await expect(button('1枚伏せる')).toBeEnabled()
  await button('1枚伏せる').click()
  const field = page.locator('section[aria-label="場"]')
  await expect(field.getByLabel('伏せ札')).toHaveCount(1)
  await button('ダウト').click()
  await expect(field.getByLabel('伏せ札')).toHaveCount(0)
  await button('場札をすべて引き取る').click()
  await expect(field).toContainText('場は空です')
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    await page.evaluate(() => {
      document.documentElement.style.fontSize = '140%'
      document.documentElement.dataset.theme = 'dark'
    })
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
    ).toBeTruthy()
  }
  expect(errors).toEqual([])
})

test('online table uses the server view and the viewer cannot act', async ({ page, browser }) => {
  const peer = await browser.newPage({ viewport: { width: 360, height: 820 } })
  const observer = await browser.newPage()
  try {
    await page.goto('/#/presets')
    await page.getByLabel('お手本').selectOption('doubt')
    await expect(page.getByLabel('公開範囲')).toBeVisible()
    await page.getByRole('button', { name: '部屋を作る', exact: true }).click()
    const link = page.getByLabel('招待リンク', { exact: true })
    await expect(link).toBeVisible({ timeout: 25000 })
    await page.getByRole('button', { name: '設定を変更' }).click()
    await page.getByLabel('部屋名', { exact: true }).fill('ダウトの試遊')
    await page.getByRole('button', { name: '設定を保存' }).click()
    await expect(page.getByRole('heading', { name: 'ダウトの試遊' })).toBeVisible()
    const url = await link.inputValue()
    await peer.goto(url)
    await peer.getByRole('button', { name: '参加する', exact: true }).click()
    await peer.getByRole('button', { name: '準備完了', exact: true }).click()
    await page.getByRole('button', { name: '対局を始める' }).click()
    await observer.goto(url.replace('#/room/', '#/watch/'))
    await expect(observer.getByText('場は空です')).toBeVisible()
    const hostFirst = await page.getByRole('button', { name: '1枚伏せる' }).count()
    const [actor, opponent] = hostFirst ? [page, peer] : [peer, page]
    await actor.locator('.hand button').first().click()
    await actor.getByRole('button', { name: '1枚伏せる' }).click()
    await expect(observer.locator('.pile').getByLabel('伏せ札')).toHaveCount(1)
    await expect(observer.getByRole('button', { name: 'ダウト' })).toHaveCount(0)
    await opponent.getByRole('button', { name: 'ダウト', exact: true }).click()
    await expect(observer.locator('.pile').getByText(/ダウト(成功|失敗)/)).toBeVisible()
    await expect(observer.locator('.pile').getByLabel('伏せ札')).toHaveCount(0)
    await expect(peer.locator('.pile').getByText(/ダウト(成功|失敗)/)).toBeVisible()
    peer.once('dialog', (dialog) => dialog.accept())
    await peer.getByRole('button', { name: '投了する' }).click()
    await expect(page.getByText('終局', { exact: true })).toBeVisible()
    await observer.getByRole('button', { name: '最初へ' }).click()
    await expect(observer.getByText('場は空です')).toBeVisible()
    await observer.getByRole('button', { name: '1手進める' }).click()
    await expect(observer.locator('.pile').getByLabel('伏せ札')).toHaveCount(1)
    await observer.getByRole('button', { name: '終局へ' }).click()
    await expect(observer.getByText('終局', { exact: true })).toBeVisible()
  } finally {
    await peer.close()
    await observer.close()
  }
})

test('a saved draft can add its own operation and state without changing the app', async ({
  page,
}) => {
  await page.goto('/#/presets')
  await page.getByRole('button', { name: 'コード', exact: true }).click()
  await page.getByLabel('新しい配置ID').fill('gift')
  await page.getByRole('button', { name: 'ルールを追加' }).click()
  await page.getByLabel('AssemblyScript').fill(`
export function GiveOne(): void {
  currentPlayer.hand[0].move(players[1])
  turnState["gift"] = "1"
}
export function CanGive(): bool {
  return turnState["gift"] == ""
}
`)
  await page.getByLabel('編集するファイル').selectOption({ label: 'preset.toml' })
  const toml = page.getByLabel('プリセットのTOML')
  await toml.fill(
    (await toml.inputValue()) +
      `
[[actions]]
id="gift"
type="button"
label="席2に渡す"
enabled={fn="CanGive"}
onClick="GiveOne"
`,
  )
  await page.getByRole('button', { name: '下書き保存' }).click()
  await page.getByLabel('お手本').selectOption('doubt')
  await page.getByLabel('お手本').selectOption('draft')
  await page.getByRole('button', { name: '試し対局を始める' }).click()
  const give = page.getByRole('button', { name: '席2に渡す' })
  await expect(give).toBeEnabled({ timeout: 25000 })
  await give.click()
  await expect(page.locator('.hand button')).toHaveCount(10)
  await expect(give).toBeDisabled()
  await expect(page.getByText('席1の手番')).toBeVisible()
})

test('rapid rank keys preserve order, undo and submit the final preview', async ({ page }) => {
  await page.goto('/#/rules')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('試し対局を始める').click()
  const hand = page.locator('.hand button')
  await expect(hand).toHaveCount(11, { timeout: 25000 })
  const ranks = await hand.evaluateAll((nodes) => nodes.map((n) => n.getAttribute('data-rank')!))
  const key = (rank: string) => (rank === 'A' ? '1' : rank === 'T' ? '0' : rank.toLowerCase())
  const selected = hand.and(page.locator('[aria-pressed=true]'))
  await page.keyboard.type(ranks.slice(0, 4).map(key).join(''))
  await expect(selected).toHaveCount(4)
  await page.keyboard.press('Control+z')
  await expect(selected).toHaveCount(3)
  await page.keyboard.press('Control+Shift+z')
  await expect(selected).toHaveCount(4)
  await page.keyboard.press('b')
  await expect(selected).toHaveCount(0)
  await page.keyboard.press('Shift+b')
  await expect(selected).toHaveCount(4)
  await page.keyboard.press('Backspace')
  await expect(selected).toHaveCount(3)
  await page.keyboard.press('Escape')
  await expect(selected).toHaveCount(0)
  await page.keyboard.type(key(ranks[0]) + '=' + key(ranks[1]) + '^' + key(ranks[2]))
  await expect(button('底　1枚')).toBeVisible()
  await expect(button('指数（省略可）　1枚')).toBeVisible()
  await page.keyboard.press('Escape')
  await page.keyboard.press(key(ranks[0]))
  await page.keyboard.press('d')
  await expect(hand).toHaveCount(12)
  await expect(button('1枚引く')).toBeDisabled()
  await expect(selected).toHaveCount(1)
  await page.keyboard.press('Escape')
  await page.keyboard.press('p')
  await expect(page.getByText('席2の手番')).toBeVisible()
  const rank = await hand.first().getAttribute('data-rank')
  await page.keyboard.press(key(rank!))
  await page.keyboard.press('Enter')
  await expect(page.getByText('席3の手番')).toBeVisible()
})

test('a published preset can be reopened at an immutable revision', async ({ page }) => {
  await page.goto('/#/rules')
  await page.getByLabel('お手本').selectOption('doubt')
  await expect(page.getByLabel('作品名')).toBeVisible()
  await page.getByLabel('作品名').fill('伏せ札の例')
  await page.getByRole('button', { name: 'この版を公開' }).click()
  const link = page.getByRole('link', { name: 'この版の共有リンク' })
  await expect(link).toBeVisible({ timeout: 25000 })
  const href = await link.getAttribute('href')
  await page.getByLabel('説明・変更点').fill('説明の追加')
  await page.getByRole('button', { name: 'この版を公開' }).click()
  await expect(page.getByLabel('版を選択').locator('option')).toHaveCount(2, { timeout: 25000 })
  await page.getByRole('button', { name: '公開プリセットを開く' }).click()
  const library = page.getByRole('dialog', { name: '公開プリセット' })
  await library.getByRole('searchbox').fill('該当しない作品名')
  await expect(library.getByText(/一致する作品がありません/)).toBeVisible()
  await library.getByRole('searchbox').fill('説明の追加')
  await library.getByRole('button', { name: '伏せ札の例 v2' }).click()
  await expect(library).toBeHidden()
  await page.goto('/#/play')
  await page.goto('/' + href)
  await expect(page.getByLabel('プリセットのTOML')).toHaveValue(/ダウト/)
  await expect(page.getByLabel('版を選択')).toHaveValue(href!.split('/').at(-1)!)
})

test('visual editor changes event order, labels and parameters in the same project', async ({
  page,
}) => {
  await page.goto('/#/rules')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await page.getByLabel('配札枚数').fill('5')
  await page.getByLabel('配札枚数').blur()
  await button('イベント').click()
  await button('cutを上へ').click()
  await button('コード').click()
  const toml = page.getByLabel('プリセットのTOML')
  await expect(toml).toHaveValue(/handSize\s*=\s*5/)
  await expect(toml).toHaveValue(/onPlay\s*=\s*\[\s*["']numbers["'],\s*["']cut/)
  await button('編集を元に戻す').click()
  await expect(toml).toHaveValue(/onPlay\s*=\s*\[\s*["']numbers["'],\s*["']joker/)
  await button('編集をやり直す').click()
  await button('ボタン・表示').click()
  await page.getByRole('button', { name: /^1枚引く/ }).click()
  await page.getByLabel('ボタン名').fill('山から取る')
  await page.getByLabel('ボタン名').blur()
  await button('試し対局を始める').click()
  await expect(button('山から取る')).toBeEnabled({ timeout: 25000 })
  await expect(page.locator('.hand button')).toHaveCount(5)
})

test('a draw button template is playable with the minimal game', async ({ page }) => {
  await page.goto('/#/rules/compose/empty')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('イベント').click()
  await page.getByLabel('新しい配置ID').fill('take')
  await page.getByLabel('ひな形').selectOption('draw')
  await button('ルールを追加').click()
  await expect(page.getByLabel('AssemblyScript')).toHaveValue(/deck\[0\].move/)
  await button('試し対局を始める').click()
  await expect(button('1枚引く')).toBeEnabled({ timeout: 25000 })
  await button('1枚引く').click()
  await expect(button('1枚引く')).toBeDisabled()
})

test('number choices and deck totals survive a trial with the tab and edit history', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 820 })
  await page.goto('/#/rules')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await expect(page.getByRole('heading', { name: 'ルールとプリセット' })).toBeVisible()
  await expect(page.getByLabel('誤宣言で引く枚数')).toHaveValue('same')
  await page.getByLabel('誤宣言で引く枚数').selectOption('fixed')
  await page.getByLabel('誤宣言の指定枚数').fill('2')
  const half = page.getByRole('checkbox', { name: '半素数', exact: true })
  await half.focus()
  await page.keyboard.press('Space')
  await expect(half).toBeChecked()
  await expect(page.getByText('お手本から変更あり')).toBeVisible()
  await expect(page.getByLabel('Asの枚数')).toBeVisible()
  await page.getByLabel('Asの枚数').fill('0')
  await page.getByLabel('Asの枚数').blur()
  await expect(page.getByText('1組 53枚')).toBeVisible()
  await button('コード').click()
  const toml = page.getByLabel('プリセットのTOML')
  await expect(toml).toHaveValue(/kind = "prime,semiprime"/)
  await expect(toml).toHaveValue(/penalty = 2/)
  await expect(toml).toHaveValue(/As = 0/)
  await button('対局・公開へ').click()
  await expect(page.getByRole('complementary', { name: '対局と公開' })).toBeFocused()
  await button('試し対局を始める').click()
  await expect(button('1枚引く')).toBeEnabled({ timeout: 25000 })
  await button('編集に戻る').click()
  await expect(toml).toBeVisible()
  await expect(button('試し対局を始める')).toBeFocused()
  await button('編集を元に戻す').click()
  await expect(toml).not.toHaveValue(/As = 0/)
  await button('お手本に戻す').click()
  await button('基本設定').click()
  await expect(half).not.toBeChecked()
  await expect(page.getByText('1組 54枚')).toBeVisible()
})

test('file controls round-trip a project and keep custom parameter values editable', async ({
  page,
}) => {
  await page.goto('/#/presets')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('コード').click()
  const toml = page.getByLabel('プリセットのTOML')
  const custom = (await toml.inputValue()).replace('kind = "prime"', 'kind = "custom"')
  await toml.fill(custom)
  await button('ファイル').click()
  const download = page.waitForEvent('download')
  await button('一式を書き出す').click()
  const json = await download
  expect(json.suggestedFilename()).toBe('preset.qk.json')
  await page.keyboard.press('Escape')
  await page.getByLabel('お手本').selectOption('doubt')
  await button('ファイル').click()
  const picker = page.waitForEvent('filechooser')
  await button('ファイルを読み込む').click()
  await (
    await picker
  ).setFiles({
    name: 'preset.qk.json',
    mimeType: 'application/json',
    buffer: await readFile(await json.path()),
  })
  await expect(page.getByRole('dialog')).toBeHidden()
  await expect(toml).toHaveValue(custom)
  await button('基本設定').click()
  await expect(page.getByLabel('出せる数')).toHaveValue('custom')
})

test('preset controls fit narrow and enlarged layouts, including advanced settings', async ({
  page,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.prefs',
      JSON.stringify({
        textSize: 140,
        cardSize: 140,
        theme: 'dark',
        accent: '#ffbb22',
        fourColor: true,
      }),
    ),
  )
  await page.goto('/#/rules/compose/beginner')
  await expect(page.getByText('1組 42枚')).toBeVisible()
  await page.evaluate(() => document.fonts.ready)
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    for (const tab of ['基本設定', 'イベント', 'ボタン・表示', 'コード']) {
      await button(tab).click()
      if (tab === '基本設定') await expect(page.getByLabel('Ksの枚数')).toBeVisible()
      if (tab === 'ボタン・表示') await page.getByRole('button', { name: /^1枚引く/ }).click()
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth),
        tab + ' ' + width,
      ).toBeLessThanOrEqual(width)
    }
  }
})

test('wide editor shows the rules, deck and play settings side by side', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/#/rules')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const field = (label: string) => page.getByLabel(label, { exact: true })
  const game = await field('ゲーム名').boundingBox()
  const copies = page.getByRole('combobox', { name: '組数', exact: true })
  const deck = await copies.boundingBox()
  const play = await button('試し対局を始める').boundingBox()
  expect(game!.x + game!.width).toBeLessThan(deck!.x)
  expect(deck!.x + deck!.width).toBeLessThan(play!.x)
  await expect(field('Asの枚数')).toBeVisible()
  await expect(field('作品名')).toBeVisible()
  await expect(field('初期値')).toBeVisible()
  await button('イベント').click()
  const start = page.getByRole('button', { name: /開始時の配札/ })
  await start.focus()
  await page.keyboard.press('Enter')
  await expect(start).toHaveAttribute('aria-pressed', 'true')
  await expect(button('stockを下へ')).toBeVisible()
  await expect(page.getByRole('combobox', { name: 'Penalty', exact: true })).toBeVisible()
  await button('ボタン・表示').click()
  const number = page.getByRole('button', { name: /^場の数/ })
  await number.click()
  const edit = field('見出し')
  expect((await number.boundingBox())!.x).toBeLessThan((await edit.boundingBox())!.x)
  await edit.fill('今回の数')
  await edit.blur()
  await button('下へ').click()
  await expect(page.getByRole('button', { name: /^今回の数/ })).toHaveAttribute(
    'aria-pressed',
    'true',
  )
  await expect(edit).toHaveValue('今回の数')
  await field('表示ID').fill('score')
  await button('状態表示を追加').click()
  await expect(edit).toHaveValue('score')
  await button('表示を削除').click()
  await expect(edit).not.toHaveValue('score')
  await page.setViewportSize({ width: 360, height: 820 })
  const draw = page.getByRole('button', { name: /^1枚引く/ })
  await draw.click()
  await button('一覧へ').click()
  await expect(draw).toBeFocused()
  await button('基本設定').click()
  expect((await copies.boundingBox())!.y).toBeGreaterThan(
    (await field('ゲーム名').boundingBox())!.y,
  )
  expect((await button('試し対局を始める').boundingBox())!.y).toBeGreaterThan(
    (await field('Ksの枚数').boundingBox())!.y,
  )
})
