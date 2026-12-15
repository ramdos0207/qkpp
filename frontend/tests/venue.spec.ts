import { test, expect, type Page } from '@playwright/test'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })

async function declare(page: Page, value: string, finish = false) {
  await page.getByLabel('宣言された数または式').fill(value)
  await button(page, '判定する').click()
  if (finish) await page.getByLabel('上がり', { exact: true }).check()
  await button(page, '記録する').click()
}

test('venue clocks skip finished seats, distinguish 57 from its expression and allow undo', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 780 })
  await page.goto('/#/math/live')
  await button(page, '記録係').click()
  await page.getByText('卓と時計の設定').click()
  await button(page, '席を追加').click()
  await button(page, '時計を開始').click()
  await declare(page, '57')
  await expect(page.getByText('先手 の手番')).toBeVisible()
  await declare(page, '57=3*19')
  await expect(page.getByText('後手 の手番')).toBeVisible()
  await declare(page, 'QK', true)
  await expect(page.getByText('第3席 の手番')).toBeVisible()
  await button(page, 'パスを記録').click()
  await expect(page.getByText('先手 の手番')).toBeVisible()
  await button(page, 'パスを記録').click()
  await expect(page.getByText('第3席 の手番')).toBeVisible()
  await declare(page, 'X', true)
  await expect(page.getByRole('heading', { name: '終局' })).toBeVisible()
  await expect(page.locator('.clock .seat strong')).toHaveText(['3位', '1位', '2位'])
  await expect(button(page, '時計を開始')).toBeDisabled()
  await expect(page.locator('main pre')).toContainText('後手:QK#')
  await page.reload()
  await expect(page.locator('.clock .seat strong')).toHaveText(['3位', '1位', '2位'])
  await button(page, '1手戻す').click()
  await expect(page.getByText('第3席 の手番')).toBeVisible()
  await expect(button(page, '時計を開始')).toBeEnabled()
  await expect(page.locator('main pre')).not.toContainText('第3席:X#')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360)
})

test('venue reload pauses the clock at the elapsed time and a pass can be undone', async ({
  page,
}) => {
  await page.clock.install()
  await page.goto('/#/math/live')
  await button(page, '記録係').click()
  const first = page.locator('.clock .seat strong').first()
  await button(page, '時計を開始').click()
  await page.clock.fastForward(12300)
  await expect(first).toHaveText(/0:4[678]/)
  await page.reload()
  await expect(button(page, '時計を開始')).toBeVisible()
  await expect(first).toHaveText(/0:4[678]/)
  await button(page, '時計を開始').click()
  await page.clock.fastForward(5100)
  await button(page, 'パスを記録').click()
  await expect(page.getByText('後手 の手番')).toBeVisible()
  await button(page, '1手戻す').click()
  await expect(first).toHaveText(/0:4[0123]/)
  await expect(button(page, '時計を開始')).toBeVisible()
})

test('a score sheet stays downloadable when device storage is full', async ({ page }) => {
  await page.addInitScript(() => {
    const original = Storage.prototype.setItem
    Storage.prototype.setItem = function (key, value) {
      if (key === 'qk.sheet' || key.startsWith('qk.live.'))
        throw new DOMException('Full', 'QuotaExceededError')
      original.call(this, key, value)
    }
  })
  await page.goto('/#/math/live')
  await button(page, '記録係').click()
  await declare(page, 'QK')
  await expect(page.locator('main [role=alert]')).toContainText('端末に記録を保存できません')
  await button(page, '記録を確認').click()
  await expect(page.locator('main textarea')).toHaveValue('先手:QK')
  await expect(page.locator('main [role=alert]')).toContainText('下書きを保存できません')
  const pending = page.waitForEvent('download')
  await button(page, '数譜を保存').click()
  expect((await pending).suggestedFilename()).toMatch(/\.txt$/)
})
