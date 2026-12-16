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
    await page.getByText('オンラインで遊ぶ').click()
    await page.getByRole('button', { name: '部屋を作る', exact: true }).click()
    const link = page.getByLabel('招待リンク')
    await expect(link).toBeVisible({ timeout: 25000 })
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
