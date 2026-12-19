import { requireFeatures } from './features'
import { test, expect } from '@playwright/test'
import { exactPosition, position, skyWindow } from '../src/stats/model'

test('spiral positions remain exact through 512 digits and across a ring boundary', () => {
  for (let n = 1; n <= 10000; n++) {
    const [x, y] = exactPosition(String(n))
    const [expectedX, expectedY] = position(n)
    if (Number(x) !== expectedX || Number(y) !== expectedY) throw Error('spiral ' + n)
  }
  const k = 2n * 10n ** 255n
  const corner = (2n * k + 1n) ** 2n
  expect(String(corner)).toHaveLength(512)
  expect(exactPosition(String(corner))).toEqual([k, k])
  expect(exactPosition(String(corner + 1n))).toEqual([k + 1n, k])
  const known = [String(corner - 1n), String(corner), String(corner + 1n), '47']
  expect(skyWindow(11, String(corner), known).map(({ x, y }) => [x, y])).toEqual([
    [4, 5],
    [5, 5],
    [6, 5],
  ])
  expect(skyWindow(11, '1213', []).find((p) => p.n === '1213')).toMatchObject({ x: 5, y: 5 })
})

test('personal stars light up on home and zoom to large numbers without losing precision', async ({
  page,
}) => {
  requireFeatures('stats')
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/math/lookup/47')
  await expect(page.getByText('No.15', { exact: true })).toBeVisible()
  await page.goto('/')
  await expect(page.locator('a.stars [data-prime="47"]')).toHaveClass(/star/)
  const value = '2305843009213693951'
  await page.goto('/#/math/lookup/' + value)
  await expect(page.getByRole('heading', { name: '素数', exact: true })).toBeVisible()
  await page.goto('/#/stats/sky')
  await page.getByLabel('出会った素数から探す').selectOption(value)
  await expect(page.locator('.sky b.num')).toHaveText(value)
  await page.getByRole('button', { name: '拡大', exact: true }).click()
  await expect(page.locator('.sky b.num')).toHaveText(value)
  await expect(page.locator('.sky')).toContainText('11 × 11')
  await page.getByRole('button', { name: '図鑑で見る' }).click()
  await expect(page.getByRole('dialog')).toContainText(value)
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: '中心に戻る' }).click()
  await expect(page.locator('.sky')).toContainText('1 〜 961')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360)
})
