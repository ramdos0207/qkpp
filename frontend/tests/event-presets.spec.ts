import { readFile } from 'node:fs/promises'
import { test, expect, type Page } from '@playwright/test'

const standard = '素数大富豪（標準）'
const item = (page: Page, name: string) => page.getByRole('article', { name, exact: true })
async function openPreset(page: Page, name: string, version?: string) {
  const work = item(page, name)
  if (version) await work.getByRole('combobox').selectOption({ label: version })
  await work.getByRole('link', { name: /^開く/ }).click()
  await expect(page.getByRole('button', { name: '基本設定' })).toBeVisible()
}

const save = (page: Page) => page.getByRole('button', { name: '保存', exact: true }).click()
const library = (page: Page) => page.getByRole('link', { name: 'プリセット一覧' }).click()

test('TOML presets compile and play on the server, with per-viewer cards and undo', async ({
  page,
}) => {
  const errors: string[] = []
  const commands: string[] = []
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => {
      const { op, data } = JSON.parse(String(payload))
      if (op !== 'trial.run') return
      commands.push(data.command.op)
      if (data.command.project || data.command.sources || data.command.bundle || data.command.wasm)
        errors.push('Trial should only reference a server build')
      if (data.command.op === 'events.start' && !data.command.buildId) errors.push('No build ID')
    })
  })
  page.on('pageerror', (e) => errors.push(e.message))
  await page.goto('/#/presets')
  await openPreset(page, standard)
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await expect(page.getByLabel('プリセットのTOML')).toHaveValue(/素数大富豪/)
  await page.getByText('botを作る・公開する').click()
  await expect(page.getByLabel('botのAssemblyScript')).toHaveValue(/function rememberPrimes/)
  await button('試し対局を始める').click()
  await button('botに1手任せる').click({ timeout: 25000 })
  await button('1手戻す').click()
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
  expect(commands).toEqual(
    expect.arrayContaining(['events.start', 'events.bot', 'events.act', 'events.undo']),
  )
  await library(page)
  await openPreset(page, 'ダウト')
  await button('試し対局を始める').click()
  await expect(button('1枚伏せる')).toBeDisabled({ timeout: 25000 })
  await button('推定勝率を表示').click()
  const rates = page.getByRole('region', { name: '推定勝率' })
  await expect(rates).toContainText(/bot対局[1-9]/, { timeout: 15000 })
  await expect(rates.locator('b')).toHaveCount(3)
  await expect(button('因数を追加')).toHaveCount(0)
  await expect(button('伏せる札　0枚')).toBeVisible()
  await page.locator('.hand button').first().focus()
  await page.keyboard.press('Enter')
  await expect(button('1枚伏せる')).toBeEnabled()
  await button('1枚伏せる').click()
  await expect(rates).toHaveCount(0)
  const field = page.locator('section[aria-label="場"]')
  await expect(field.getByLabel('伏せ札')).toHaveCount(1)
  await expect(field).toContainText('席1の宣言 A')
  await expect(page.getByText('この宣言を疑いますか？')).toBeVisible()
  await button('見送る').click()
  await expect(page.getByText('席3の手番')).toBeVisible()
  await expect(field).toContainText('席1の宣言 A')
  await button('ダウト').click()
  await expect(field.getByLabel('伏せ札')).toHaveCount(0)
  await expect(field).toContainText(/席[13]が場札1枚を引き取ります。/)
  await page.evaluate(() => {
    document.documentElement.style.fontSize = '140%'
    document.documentElement.dataset.theme = 'dark'
  })
  async function checkWidth() {
    for (const width of [360, 767, 768, 769, 1280]) {
      await page.setViewportSize({ width, height: 820 })
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
      ).toBeTruthy()
    }
  }
  await checkWidth()
  await button('場札をすべて引き取る').click()
  await expect(field).toContainText('場は空です')
  await expect(field).toContainText('次の宣言 2')
  await button('botに1手任せる').click()
  await expect(field).toContainText('の宣言 2')
  await expect(field.getByLabel('伏せ札')).toHaveCount(1)
  await button('1手戻す').click()
  await expect(field).toContainText('次の宣言 2')
  await checkWidth()
  expect(errors).toEqual([])
})

test('online table uses the server view and the viewer cannot act', async ({ page, browser }) => {
  const peer = await browser.newPage({ viewport: { width: 360, height: 820 } })
  const observer = await browser.newPage()
  try {
    await page.goto('/#/presets')
    await openPreset(page, 'ダウト')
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
    await expect(observer.getByRole('button', { name: '推定勝率を表示' })).toHaveCount(0)
    const hostFirst = await page.getByRole('button', { name: '1枚伏せる' }).count()
    const [actor, opponent] = hostFirst ? [page, peer] : [peer, page]
    await actor.locator('.hand button').first().click()
    await actor.getByRole('button', { name: '1枚伏せる' }).click()
    await expect(observer.locator('.pile').getByLabel('伏せ札')).toHaveCount(1)
    await expect(opponent.getByText('この宣言を疑いますか？')).toBeVisible()
    await expect(actor.getByText('この宣言を疑いますか？')).toHaveCount(0)
    await expect(observer.getByText('この宣言を疑いますか？')).toHaveCount(0)
    await expect(observer.getByRole('button', { name: 'ダウト' })).toHaveCount(0)
    await opponent.getByRole('button', { name: 'ダウト', exact: true }).click()
    await expect(observer.locator('.pile').getByText(/ダウト(成功|失敗)/)).toBeVisible()
    await expect(observer.locator('.pile').getByLabel('伏せ札')).toHaveCount(0)
    await expect(observer.locator('.pile')).toContainText('が場札1枚を引き取ります。')
    await expect(peer.locator('.pile').getByText(/ダウト(成功|失敗)/)).toBeVisible()
    peer.once('dialog', (dialog) => dialog.accept())
    await peer.getByRole('button', { name: '投了する' }).click()
    await expect(page.getByText('終局', { exact: true })).toBeVisible()
    await expect(page.locator('.pile')).not.toContainText(/次の宣言|引き取ります/)
    await observer.getByRole('button', { name: '推定勝率を表示' }).click()
    const graph = observer.getByLabel('勝率グラフで局面を選択')
    await expect(graph).toHaveValue('3', { timeout: 15000 })
    await expect(graph).toHaveAttribute('aria-valuetext', '3手後、推定勝率100.0%')
    await observer.getByLabel('勝率を表示する人').selectOption('1')
    await expect(graph).toHaveAttribute('aria-valuetext', '3手後、推定勝率0.0%')
    await graph.focus()
    await observer.keyboard.press('ArrowLeft')
    await expect(observer.locator('.pile')).toContainText(/ダウト(成功|失敗)/)
    await expect(graph).toHaveValue('2')
    await observer.evaluate(() => {
      document.documentElement.style.fontSize = '140%'
      document.documentElement.dataset.theme = 'dark'
    })
    for (const width of [360, 767, 768, 769, 1280]) {
      await observer.setViewportSize({ width, height: 820 })
      expect(
        await observer.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
      ).toBeTruthy()
    }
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
  await openPreset(page, standard)
  await page.getByRole('button', { name: 'コード', exact: true }).click()
  await page.getByLabel('ファイル名', { exact: true }).fill('gift')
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
  await page.getByRole('button', { name: 'ファイル', exact: true }).click()
  await page.getByRole('button', { name: 'この端末に下書き保存' }).click()
  await library(page)
  await page.getByRole('link', { name: 'この端末の下書きを開く' }).click()
  await page.getByRole('button', { name: '試し対局を始める' }).click()
  const give = page.getByRole('button', { name: '席2に渡す' })
  await expect(give).toBeEnabled({ timeout: 25000 })
  await give.click()
  await expect(page.locator('.hand button')).toHaveCount(10)
  await expect(give).toBeDisabled()
  await expect(page.getByText('席1の手番')).toBeVisible()
})

test('classic play keeps the rank order and the field free of numeric declarations', async ({
  page,
}) => {
  await page.goto('/#/rules/trial/classic')
  const hand = page.getByRole('group', { name: '手札', exact: true })
  const play = page.getByRole('button', { name: '出す', exact: true })
  await expect(play).toBeDisabled({ timeout: 25000 })
  await expect(hand.locator('.card-btn').first()).toHaveAttribute('data-rank', '3')
  await expect(page.getByRole('button', { name: '因数を追加' })).toHaveCount(0)
  await hand.getByRole('button', { name: 'ダイヤ3' }).click()
  await play.click()
  const field = page.getByRole('region', { name: '場', exact: true })
  await expect(field.getByRole('img', { name: 'ダイヤ3' })).toBeVisible()
  await expect(field).not.toContainText('場の数')
  await expect(field).not.toContainText('大きい数')
})

test('rapid rank keys preserve order, undo and submit the final preview', async ({ page }) => {
  await page.goto('/#/rules/compose/standard')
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
  await expect(page.getByRole('button', { name: /^底\s+1枚\s+\S+/ })).toBeVisible()
  await expect(page.getByRole('button', { name: /^指数（省略可）\s+1枚\s+\S+/ })).toBeVisible()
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

test('the library opens a specific official version and the guide keeps edits intact', async ({
  page,
}) => {
  await page.goto('/#/rules')
  await expect(page.getByRole('heading', { name: 'ルールとプリセット' })).toBeVisible()
  await expect(
    page.getByRole('region', { name: '公式プリセット' }).getByRole('article'),
  ).toHaveCount(5)
  await expect(item(page, '合成数大富豪')).toContainText('素因数分解の式')
  await expect(page.getByLabel('ゲーム名')).toHaveCount(0)
  await expect(item(page, standard).getByRole('combobox')).toHaveValue('v3')
  await openPreset(page, standard, 'v1')
  await expect(page).toHaveURL(/#\/rules\/compose\/standard\/v1$/)
  await expect(page.getByRole('heading', { name: standard + ' v1' })).toBeVisible()
  await page.getByRole('button', { name: 'コード', exact: true }).click()
  await page.getByLabel('編集するファイル').selectOption('stock')
  await expect(page.getByLabel('AssemblyScript', { exact: true })).not.toHaveValue(/revealed/)
  await page.getByRole('button', { name: 'ビルドを確認' }).click()
  await expect(page.getByText('ビルドに成功しました。')).toBeVisible({ timeout: 25000 })
  await page.getByLabel('AssemblyScript', { exact: true }).fill('// 編集中')
  await expect(page.getByRole('heading', { name: 'AssemblyScript の書き方' })).toHaveCount(0)
  const popup = page.waitForEvent('popup')
  await page.getByRole('link', { name: 'AssemblyScript の書き方' }).click()
  const guide = await popup
  await expect(guide).toHaveURL(/#\/guide\/assemblyscript$/)
  await guide.getByRole('button', { name: '組み込みオブジェクト一覧' }).press('Enter')
  await expect(guide.getByRole('heading', { name: '組み込みオブジェクト一覧' })).toBeFocused()
  for (const key of [
    'deck',
    'players',
    'action',
    'viewer',
    'games',
    'local',
    'gameState',
    'turnState',
  ]) {
    await expect(guide.getByRole('term').getByText(key, { exact: true })).toBeVisible()
  }
  await guide.close()
  await expect(page.getByLabel('AssemblyScript', { exact: true })).toHaveValue('// 編集中')
  await library(page)
  await openPreset(page, standard)
  await page.getByRole('button', { name: 'コード', exact: true }).click()
  await page.getByLabel('編集するファイル').selectOption('stock')
  await expect(page.getByLabel('AssemblyScript', { exact: true })).not.toHaveValue(/revealed/)
  await library(page)
  await openPreset(page, standard, 'v2')
  await page.getByRole('button', { name: 'コード', exact: true }).click()
  await page.getByLabel('編集するファイル').selectOption('stock')
  await expect(page.getByLabel('AssemblyScript', { exact: true })).toHaveValue(/revealed/)
  await page.goto('/#/rules/compose/standard/v99')
  await expect(page.getByRole('alert')).toContainText('この版はありません')
  await expect(page.getByLabel('ゲーム名')).toHaveCount(0)
})

test('saving a preset creates a personal publication and keeps old revisions editable', async ({
  page,
  browser,
}) => {
  test.setTimeout(120000)
  const name = '配札の例'
  await page.goto('/#/rules')
  await openPreset(page, standard)
  const hand = page.getByLabel('配札枚数')
  await hand.fill('6')
  await save(page)
  const dialog = page.getByRole('dialog')
  await expect(dialog).toHaveAccessibleName('公開プリセットとして保存')
  await expect(dialog.getByRole('button', { name: '公開して保存' })).toBeDisabled()
  await expect(dialog).toContainText('ソースも全員に公開')
  await dialog.getByRole('button', { name: 'キャンセル' }).click()
  await expect(hand).toHaveValue('6')
  await save(page)
  await dialog.getByLabel('作品名').fill(name)
  await dialog.getByRole('button', { name: '公開して保存' }).click()
  const link = page.getByRole('link', { name: 'この版の共有リンク' })
  await expect(link).toBeVisible({ timeout: 25000 })
  const href = await link.getAttribute('href')
  expect(page.url()).toContain(href)
  await hand.fill('7')
  await save(page)
  await expect(dialog).toHaveAccessibleName('新しい版として保存')
  await expect(dialog.getByLabel('作品名')).toHaveValue(name)
  await dialog.getByLabel('説明', { exact: true }).fill('配札は7枚')
  await dialog.getByRole('button', { name: '新版を公開' }).click()
  await expect(page.getByRole('heading', { name: name + ' v2' })).toBeVisible({ timeout: 25000 })
  await library(page)
  await page.getByRole('searchbox').fill('該当しない作品名')
  await expect(page.getByText(/一致する作品がありません/)).toBeVisible()
  await page.getByRole('searchbox').fill('配札は7枚')
  await expect(page.getByRole('region', { name: '自分の公開プリセット' })).toContainText(name)
  await expect(item(page, name).locator('option')).toHaveCount(2)
  await openPreset(page, name, 'v1')
  await expect(hand).toHaveValue('6')
  await page.getByRole('button', { name: 'コード', exact: true }).click()
  await expect(page.getByLabel('編集するファイル').locator('option[value=strategy]')).toHaveCount(0)
  await page.getByRole('button', { name: '基本設定', exact: true }).click()
  await expect(link).toHaveAttribute('href', href!)
  await hand.fill('8')
  await save(page)
  await expect(dialog).toContainText('最新版 v2')
  await dialog.getByRole('button', { name: '新版を公開' }).click()
  await expect(page.getByRole('heading', { name: name + ' v3' })).toBeVisible({ timeout: 25000 })
  const peer = await browser.newPage()
  try {
    await peer.goto('/#/rules')
    await expect(peer.getByRole('region', { name: 'ほかの人の公開プリセット' })).toContainText(name)
    await expect(
      item(peer, name).getByRole('button', { name: 'プリセットを削除する' }),
    ).toHaveCount(0)
    await openPreset(peer, name, 'v2')
    await expect(peer.getByLabel('配札枚数')).toHaveValue('7')
    await peer.getByText('botを作る・公開する').click()
    const popup = peer.waitForEvent('popup')
    await peer.getByRole('link', { name: 'bot編集を開く' }).click()
    const editor = await popup
    const target = editor.getByLabel('対象のプリセット')
    await expect(target).toHaveValue(peer.url().split('/').at(-1)!)
    await expect(target.locator('option:checked')).toContainText('v2')
    await expect(editor.getByText('コードを公開する')).toBeVisible()
    await editor.close()
    await peer.getByLabel('配札枚数').fill('9')
    await save(peer)
    await expect(peer.getByRole('dialog')).toHaveAccessibleName('公開プリセットとして保存')
    await expect(peer.getByLabel('作品名')).toHaveValue('')
    await peer.getByLabel('作品名').fill('自分の配札')
    await peer.getByRole('button', { name: '公開して保存' }).click()
    await expect(peer.getByRole('heading', { name: '自分の配札 v1' })).toBeVisible({
      timeout: 25000,
    })
    await peer.reload()
    await expect(peer.getByLabel('配札枚数')).toHaveValue('9')
  } finally {
    await peer.close()
  }
  await page.goto('/' + href)
  await expect(hand).toHaveValue('6')
  await library(page)
  await expect(item(page, name).locator('option')).toHaveCount(3)
  await openPreset(page, name)
  await expect(hand).toHaveValue('8')
  await library(page)
  page.once('dialog', (d) => {
    expect.soft(d.message()).toContain('「' + name + '」のすべての版を削除')
    return d.accept()
  })
  await item(page, name).getByRole('button', { name: 'プリセットを削除する' }).click()
  await expect(item(page, name)).toHaveCount(0)
  await page.goto('/' + href)
  await expect(page.getByRole('alert')).toContainText('この版は公開されていません')
  await expect(hand).toHaveCount(0)
  await expect(page.getByRole('button', { name: '保存', exact: true })).toHaveCount(0)
})

test('a conflicting save preserves the edit and allows publication under a new name', async ({
  page,
}) => {
  test.setTimeout(90000)
  const name = '並行編集'
  await page.goto('/#/rules/compose/doubt')
  const dialog = page.getByRole('dialog')
  const title = dialog.getByLabel('作品名', { exact: true })
  const publish = dialog.getByRole('button', { name: '公開して保存' })
  await save(page)
  await title.fill(name)
  await publish.click()
  await expect(page.getByRole('heading', { name: name + ' v1' })).toBeVisible({ timeout: 25000 })
  const otherTab = await page.context().newPage()
  await otherTab.goto(page.url())
  await otherTab.getByRole('button', { name: 'コード', exact: true }).click()
  await expect(
    otherTab.getByLabel('編集するファイル').locator('option[value=strategy]'),
  ).toHaveCount(0)
  await otherTab.getByRole('button', { name: '基本設定', exact: true }).click()
  await otherTab.getByLabel('ゲーム名').fill('別のタブから')
  await save(otherTab)
  await otherTab.getByRole('button', { name: '新版を公開' }).click()
  await expect(otherTab.getByRole('heading', { name: name + ' v2' })).toBeVisible({
    timeout: 25000,
  })
  await otherTab.close()

  await page.getByLabel('ゲーム名').fill('手元の変更')
  await save(page)
  await dialog.getByRole('button', { name: '新版を公開' }).click()
  await expect(dialog.getByRole('alert')).toContainText('別の画面で更新', { timeout: 25000 })
  await title.fill('分けて保存')
  await publish.click()
  await expect(page.getByRole('heading', { name: '分けて保存 v1' })).toBeVisible({ timeout: 25000 })
  await expect(page.getByLabel('ゲーム名')).toHaveValue('手元の変更')

  await page.goto('/#/rules/compose/classic')
  await save(page)
  await title.fill(name)
  await publish.click()
  await expect(dialog.getByRole('alert')).toContainText('同じ名前の作品を公開済み', {
    timeout: 25000,
  })
  await page.keyboard.press('Escape')
  await library(page)
  await expect(item(page, name).locator('option')).toHaveCount(2)
  await openPreset(page, name)
  await expect(page.getByLabel('ゲーム名')).toHaveValue('別のタブから')
})

test('visual editor changes event order, labels and parameters in the same project', async ({
  page,
}) => {
  await page.goto('/#/rules/compose/standard')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await page.getByLabel('配札枚数').fill('5')
  await page.getByLabel('配札枚数').blur()
  await button('イベント').click()
  await button('cut.ts を並べ替え').press('ArrowUp')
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

test('a new strategy can play a custom button in the trial and be removed', async ({ page }) => {
  await page.goto('/#/rules/compose/empty')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('コード').click()
  await page.getByLabel('ファイル名', { exact: true }).fill('take')
  await page.getByLabel('ひな形').selectOption('draw')
  await button('ルールを追加').click()
  await page.getByText('botを作る・公開する').click()
  await expect(page.getByRole('link', { name: 'bot SDK' })).toHaveAttribute(
    'href',
    '#/guide/bot-sdk',
  )
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 820 })
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
    ).toBeTruthy()
  }
  await page.getByLabel('botのAssemblyScript').fill(`import { submit } from "./sdk"
    export function choose(level:i32, seed:i32):i32 { return submit('{"id":"take"}') }`)
  await button('試し対局を始める').click()
  await expect(button('botに1手任せる')).toBeVisible({ timeout: 25000 })
  await button('botに1手任せる').click()
  await expect(button('1枚引く')).toBeDisabled()
  await button('編集に戻る').click()
  await page.getByLabel('botのAssemblyScript').fill('')
  await page.getByLabel('編集するファイル').selectOption('')
  await expect(page.getByLabel('プリセットのTOML')).not.toHaveValue(/\[bot\]/)
  await button('試し対局を始める').click()
  await expect(button('1枚引く')).toBeEnabled({ timeout: 25000 })
  await expect(button('botに1手任せる')).toHaveCount(0)
})

test('a draw button template is playable with the minimal game', async ({ page }) => {
  await page.goto('/#/rules/compose/empty')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('イベント').click()
  const filename = page.getByLabel('ファイル名', { exact: true })
  await expect(page.getByText('.ts', { exact: true })).toBeVisible()
  await filename.fill('play.ts')
  await filename.press('Enter')
  await expect(page.getByRole('alert')).toContainText('このファイル名は使用中')
  await filename.fill('take.ts')
  await expect(filename).toHaveValue('take')
  await page.getByLabel('ひな形').selectOption('draw')
  await button('ルールを追加').click()
  await expect(page.getByLabel('編集するファイル').locator('option:checked')).toHaveText('take.ts')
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
  await page.goto('/#/rules/compose/standard')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await expect(page.getByRole('heading', { name: standard + ' v3' })).toBeVisible()
  await expect(page.getByLabel('誤宣言で引く枚数')).toHaveValue('same')
  await page.getByLabel('誤宣言で引く枚数').selectOption('fixed')
  await page.getByLabel('誤宣言の指定枚数').fill('2')
  const half = page.getByRole('checkbox', { name: '半素数', exact: true })
  await half.focus()
  await page.keyboard.press('Space')
  await expect(half).toBeChecked()
  await expect(page.getByText('変更あり')).toBeVisible()
  await expect(page.getByLabel('Asの枚数')).toBeVisible()
  await page.getByLabel('Asの枚数').fill('0')
  await page.getByLabel('Asの枚数').blur()
  await expect(page.getByText('1組 53枚')).toBeVisible()
  await button('コード').click()
  const toml = page.getByLabel('プリセットのTOML')
  await expect(toml).toHaveValue(/kind = "prime,semiprime"/)
  await expect(toml).toHaveValue(/penalty = 2/)
  await expect(toml).toHaveValue(/As = 0/)
  await button('対局へ').click()
  await expect(page.getByRole('complementary', { name: '対局', exact: true })).toBeFocused()
  await button('試し対局を始める').click()
  await expect(button('1枚引く')).toBeEnabled({ timeout: 25000 })
  await button('編集に戻る').click()
  await expect(toml).toBeVisible()
  await expect(button('試し対局を始める')).toBeFocused()
  await button('編集を元に戻す').click()
  await expect(toml).not.toHaveValue(/As = 0/)
  await button('元の版に戻す').click()
  await button('基本設定').click()
  await expect(half).not.toBeChecked()
  await expect(page.getByText('1組 54枚')).toBeVisible()
})

test('file controls round-trip a project and keep custom parameter values editable', async ({
  page,
}) => {
  await page.goto('/#/presets')
  await openPreset(page, standard)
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
  await library(page)
  await openPreset(page, 'ダウト')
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
  await page.goto('/#/rules')
  const widths = [360, 767, 768, 769, 1280]
  const checkWidth = async () => {
    for (const width of widths) {
      await page.setViewportSize({ width, height: 820 })
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
        width,
      )
    }
  }
  await expect(item(page, standard)).toBeVisible()
  await checkWidth()
  await openPreset(page, '素数大富豪（初心者向け）')
  await save(page)
  await expect(page.getByRole('dialog')).toBeVisible()
  await checkWidth()
  await page.keyboard.press('Escape')
  await expect(page.getByText('1組 42枚')).toBeVisible()
  await page.evaluate(() => document.fonts.ready)
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('ボタン・表示').click()
  await page.getByRole('button', { name: /^1枚引く/ }).click()
  await page
    .getByRole('combobox', { name: '押したときの関数' })
    .selectOption({ label: '新規作成...' })
  const modal = page.getByRole('dialog')
  await expect(modal).toBeVisible()
  await checkWidth()
  expect(await modal.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBeTruthy()
  await page.keyboard.press('Escape')
  for (const width of widths) {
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
  await page.goto('/#/rules/compose/standard')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const field = (label: string) => page.getByLabel(label, { exact: true })
  const game = await field('ゲーム名').boundingBox()
  const copies = page.getByRole('combobox', { name: '組数', exact: true })
  const deck = await copies.boundingBox()
  const play = await button('試し対局を始める').boundingBox()
  const tabs = await page.getByRole('group', { name: '編集する項目' }).boundingBox()
  const code = await button('コード').boundingBox()
  expect(tabs!.x + tabs!.width).toBeCloseTo(code!.x + code!.width)
  expect(game!.x + game!.width).toBeLessThan(deck!.x)
  expect(deck!.x + deck!.width).toBeLessThan(play!.x)
  await expect(field('Asの枚数')).toBeVisible()
  await expect(button('保存')).toBeVisible()
  await expect(field('初期値')).toBeVisible()
  await button('イベント').click()
  const start = page.getByRole('button', { name: /開始時の配札/ })
  await start.focus()
  await page.keyboard.press('Enter')
  await expect(start).toHaveAttribute('aria-pressed', 'true')
  await expect(button('stock.ts を並べ替え')).toBeVisible()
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

test('parameter rows grow from either field, keep incomplete values and round-trip through TOML', async ({
  page,
}) => {
  await page.goto('/#/rules/compose/standard')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const settings = page.getByRole('region', { name: '追加の設定' })
  const keys = settings.getByLabel('キー', { exact: true })
  const values = settings.getByLabel('初期値', { exact: true })
  await expect(settings).not.toContainText('キーか初期値を入力すると次の行ができます。')
  await expect(keys).toHaveCount(1)
  await values.first().fill('12')
  await expect(keys).toHaveCount(2)
  await values.first().press('Enter')
  await expect(keys.first()).toBeFocused()
  await expect(button('保存')).toBeDisabled()
  await button('イベント').click()
  await button('基本設定').click()
  await expect(values.first()).toHaveValue('12')
  await keys.first().fill('handSize')
  await expect(settings.getByRole('status')).toContainText('使用中')
  await keys.first().fill('limit')
  await keys.first().press('Tab')
  await expect(values.first()).toBeFocused()
  await values.first().press('Enter')
  await expect(keys.nth(1)).toBeFocused()
  await keys.nth(1).fill('repeat')
  await expect(values).toHaveCount(3)
  await keys.nth(1).press('Enter')
  await expect(values.nth(1)).toBeFocused()
  await values.nth(1).fill('true')
  await values.nth(1).press('Enter')
  await keys.last().fill('repeat')
  await expect(button('保存')).toBeDisabled()
  await keys.nth(2).fill('')
  await expect(keys).toHaveCount(3)
  await expect(button('保存')).toBeEnabled()
  await button('コード').click()
  const toml = page.getByLabel('プリセットのTOML')
  await expect(toml).toHaveValue(/limit\s*=\s*12/)
  await expect(toml).toHaveValue(/repeat\s*=\s*true/)
  await button('基本設定').click()
  await button('limitを削除').click()
  await expect(keys).toHaveCount(2)
  await expect(keys.first()).toHaveValue('repeat')
  await button('編集を元に戻す').click()
  await expect(values.first()).toHaveValue('12')
  await button('編集をやり直す').click()
  await expect(keys).toHaveCount(2)
  await keys.first().fill('enabled')
  await button('コード').click()
  await expect(toml).not.toHaveValue(/repeat\s*=/)
  await expect(toml).toHaveValue(/enabled\s*=\s*true/)
})

test('event rules move by mouse, keyboard and touch with one undo per drop', async ({ page }) => {
  await page.goto('/#/rules/compose/standard')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('イベント').click()
  const handle = (id: string) => button(id + '.ts を並べ替え')
  const rows = page.getByRole('list', { name: 'ルールの実行順' }).getByRole('listitem')
  await expect(rows.getByRole('button', { name: /を[上下]へ$/ })).toHaveCount(0)
  await handle('cut').dragTo(handle('numbers'))
  await expect(rows.first()).toContainText('cut.ts')
  await button('編集を元に戻す').click()
  await expect(rows.nth(2)).toContainText('cut.ts')
  await button('編集をやり直す').click()
  await handle('cut').press('ArrowDown')
  await expect(handle('cut')).toBeFocused()
  await expect(rows.nth(1)).toContainText('cut.ts')
  await page.setViewportSize({ width: 360, height: 820 })
  await rows.first().evaluate((el) => el.scrollIntoView({ block: 'start' }))
  const center = async (id: string) => {
    const rect = (await handle(id).boundingBox())!
    return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 }
  }
  const session = await page.context().newCDPSession(page)
  await session.send('Input.dispatchTouchEvent', {
    type: 'touchStart',
    touchPoints: [await center('cut')],
  })
  await session.send('Input.dispatchTouchEvent', {
    type: 'touchMove',
    touchPoints: [await center('joker')],
  })
  await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  await expect(rows.nth(2)).toContainText('cut.ts')
  await handle('cut').dragTo(handle('factors'))
  await button('コード').click()
  await expect(page.getByLabel('プリセットのTOML')).toHaveValue(
    /onPlay\s*=\s*\[[^\]]*["']factors["'],\s*["']cut["'],\s*["']prime["']/,
  )
})

test('action function picker creates, assigns and opens handlers and conditions', async ({
  page,
}) => {
  await page.goto('/#/rules/compose/standard')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const handler = page.getByRole('combobox', { name: '押したときの関数', exact: true })
  const enabled = page.getByRole('combobox', { name: '押せる条件の関数', exact: true })
  const dialog = page.getByRole('dialog')
  const create = { label: '新規作成...' }
  await button('ボタン・表示').click()
  await page.getByLabel('操作ID').fill('gift')
  await button('ボタンを追加').click()
  await handler.selectOption({ label: 'DrawOne（stock.ts）' })
  await handler.selectOption(create)
  await button('キャンセル').click()
  await expect(handler.locator('option:checked')).toContainText('DrawOne')
  await handler.selectOption(create)
  const name = dialog.getByLabel('関数名', { exact: true })
  await expect(name).toHaveValue('OnGift')
  await name.fill('onPlay')
  await expect(button('作成して編集')).toBeDisabled()
  await name.fill('GiveOne')
  const filename = dialog.getByLabel('ファイル名', { exact: true })
  await filename.fill('stock.ts')
  await expect(button('作成して編集')).toBeDisabled()
  await filename.fill('gift.ts')
  await expect(filename).toHaveValue('gift')
  await button('作成して編集').click()
  const code = page.getByLabel('AssemblyScript', { exact: true })
  await expect(code).toBeFocused()
  await expect(code).toHaveValue(/export function GiveOne\(\): void/)
  await button('編集を元に戻す').click()
  await expect(
    page.getByLabel('編集するファイル').locator('option', { hasText: 'gift.ts' }),
  ).toHaveCount(0)
  await button('編集をやり直す').click()
  await button('ボタン・表示').click()
  await expect(handler.locator('option:checked')).toHaveText('GiveOne（gift.ts）')
  await enabled.selectOption(create)
  await expect(dialog.getByLabel('作成先')).toHaveValue('gift')
  await button('作成して編集').click()
  await expect(code).toHaveValue(/GiveOne.*CanGift\(\): bool.*return true/s)
  await expect(code).toBeFocused()
  expect(
    await code.evaluate((el: HTMLTextAreaElement) => el.value.slice(el.selectionStart)),
  ).toMatch(/^return true/)
  await button('ボタン・表示').click()
  await expect(enabled.locator('option:checked')).toHaveText('CanGift（gift.ts）')
  await button('GiveOneを編集').click()
  await code.fill(
    (await code.inputValue()).replace('void {', 'void {\n  currentPlayer.hand[0].move(players[1])'),
  )
  await button('試し対局を始める').click()
  await expect(button('gift')).toBeEnabled({ timeout: 25000 })
  await button('gift').click()
  await expect(page.locator('.hand button')).toHaveCount(10)
})
