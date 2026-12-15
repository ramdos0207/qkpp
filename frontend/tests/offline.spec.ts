import { test, expect } from '@playwright/test'

test('after one visit, a cold offline reload can judge a number and run the clock', async ({
  context,
  page,
}) => {
  test.skip(process.env.QK_PWA !== '1', 'Requires npm run build and a production preview')
  await page.goto('/')
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready
  })
  await context.setOffline(true)
  try {
    await page.goto('/#/math/live')
    await page.reload()
    await expect(page.getByText(/オフラインです/)).toBeVisible()
    await page.getByRole('button', { name: '時計を開始' }).click()
    await page.getByRole('button', { name: '一時停止' }).click()
    await page.getByLabel('宣言された数または式').fill('QK')
    await page.locator('main').getByRole('button', { name: '判定する', exact: true }).click()
    await expect(page.getByRole('heading', { name: '素数', exact: true })).toBeVisible()
    await page.goto('/#/math/lookup/1001')
    await expect(page.getByRole('heading', { name: '合成数', exact: true })).toBeVisible()
    await expect(page.getByRole('button', { name: '13', exact: true }).first()).toBeVisible()
  } finally {
    await context.setOffline(false)
  }
})
