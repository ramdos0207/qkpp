import { requireFeatures } from './features'
import { test, expect } from '@playwright/test'
import { exactPosition, position, type Entry } from '../src/stats/model'
import { initialView, knownStars, skyField, visibleStars } from '../src/stats/sky'

function played(number: string, prime = false): Entry {
  return {
    number,
    prime,
    kinds: ['play'],
    first: 1,
    firstKind: 'play',
    count: 1,
    last: 1,
    recipes: [],
    hnp: prime,
    discovery: false,
  }
}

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
  const known = knownStars([
    played(String(corner - 1n)),
    played(String(corner)),
    played(String(corner + 1n)),
    played('47', true),
  ])
  const field = skyField(known, 'met', String(corner))
  expect(visibleStars(field, { x: 0, y: 0, scale: 1 }, 10, 10).map(({ x, y }) => [x, y])).toEqual([
    [4, 5],
    [5, 5],
    [6, 5],
  ])
  expect(skyField(known, 'all', '1213').find((p) => p.n === '1213')).toMatchObject({ x: 0, y: 0 })
})

test('only encountered composites join the primes on the spiral', () => {
  const known = knownStars([
    played('0'),
    played('1'),
    played('47', true),
    played('57'),
    played('1729'),
  ])
  const field = (filter: string) => skyField(known, filter, '1')
  const all = field('all')
  expect(all.filter((p) => Number(p.n) <= 9).map((p) => p.n)).toEqual(['2', '3', '5', '7'])
  expect(all.filter((p) => p.n === '47')).toHaveLength(1)
  expect(all.find((p) => p.n === '57')).toMatchObject({ x: 4, y: -4 })
  expect(field('met').map((p) => p.n)).toEqual(['47', '57', '1729'])
  expect(field('composites').map((p) => p.n)).toEqual(['57', '1729'])
  expect(field('hnp').map((p) => p.n)).toEqual(['47'])
  expect(field('primes').some((p) => p.n === '57')).toBe(false)
})

test('personal stars light up on home and stay selected when zooming in', async ({ page }) => {
  requireFeatures('stats')
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/math/lookup/47')
  await expect(page.getByText('No.15', { exact: true })).toBeVisible()
  await page.goto('/')
  await expect(page.locator('a.stars [data-prime="47"]')).toHaveClass(/star/)
  await page.getByRole('link', { name: '夜空ビューを開く' }).click()
  const map = page.getByRole('button', { name: 'ウラムの螺旋で数を選ぶ' })
  await expect(map).toBeVisible()
  await expect(page.getByLabel('出会った数から探す')).toHaveCount(0)
  const detail = page.getByRole('region', { name: '星の詳細' })
  await expect(detail).toBeHidden()
  await page.getByLabel('表示する星').selectOption('met')
  await map.press('ArrowRight')
  await expect(detail.getByRole('heading')).toHaveText('47')
  await expect(detail).toContainText('最初の出会い')
  await page.getByRole('button', { name: '拡大', exact: true }).click()
  await expect(detail.getByRole('heading')).toHaveText('47')
  await page.getByRole('button', { name: '図鑑で見る' }).click()
  await expect(page.getByRole('dialog')).toContainText('47')
  await page.keyboard.press('Escape')
  await expect(detail).toBeVisible()
  await page.getByRole('button', { name: '中心に戻る' }).click()
  await expect(detail).toBeHidden()
  await page.getByLabel('表示する星').selectOption({ label: '実戦で出した素数だけ' })
  await expect(page.getByText('この範囲に星はありません。')).toBeVisible()
  await page.getByLabel('表示する星').selectOption('all')
  await map.press('ArrowRight')
  await expect(detail.getByRole('heading')).toHaveText('2')
  await map.press('ArrowRight')
  await expect(detail.getByRole('heading')).toHaveText('3')
  await map.press('Escape')
  await expect(detail).toBeHidden()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360)
})

test('click, drag and wheel keep the same composite at its displayed location', async ({
  page,
}) => {
  requireFeatures('stats')
  await page.goto('/#/math/lookup/57')
  await expect(page.getByRole('heading', { name: '合成数', exact: true })).toBeVisible()
  await page.goto('/#/stats/sky')
  const canvas = page.locator('.sky canvas')
  await expect(canvas).toBeVisible()
  await page.evaluate(() => document.fonts.ready)
  const rect = (await canvas.boundingBox())!
  const cx = rect.width / 2
  const cy = rect.y + rect.height / 2
  const offset = 4 * initialView.scale
  const detail = page.getByRole('region', { name: '星の詳細' })
  await page.mouse.click(cx + offset, cy - offset)
  await expect(detail.getByRole('heading')).toHaveText('57')
  await expect(detail).toContainText('合成数')
  await expect(detail).toContainText('最初の出会い')
  await expect(detail).toContainText('調べた')
  await page.getByRole('button', { name: '詳細を閉じる' }).click()
  await page.getByLabel('表示する星').selectOption('composites')
  await page.mouse.move(cx + offset, cy - offset)
  await page.mouse.down()
  await page.mouse.move(cx - offset, cy - offset, { steps: 5 })
  await page.mouse.up()
  await expect(detail).toBeHidden()
  await page.mouse.click(cx + offset, cy - offset)
  await expect(detail).toBeHidden()
  await page.mouse.click(cx - offset, cy - offset)
  await expect(detail.getByRole('heading')).toHaveText('57')
  const marker = page.locator('.sky .marker:not(.preview)')
  const markerX = () => marker.evaluate((el) => el.getBoundingClientRect().x)
  const before = await markerX()
  await page.mouse.move(cx, cy + 100)
  await page.mouse.wheel(0, -200)
  await expect.poll(markerX).toBeLessThan(before - 10)
  await page.mouse.wheel(0, 200)
  await expect.poll(markerX).toBeCloseTo(before, 0)
  await page.mouse.move(cx - offset, cy - offset)
  await page.mouse.wheel(0, -200)
  await page.mouse.click(cx - offset, cy - offset)
  await expect(detail).toContainText('57')
  const site = page.getByRole('button', { name: 'サイト全体' })
  await site.click()
  await expect(site).toHaveAttribute('aria-pressed', 'true')
  await expect(page.locator('.legend')).toContainText('発見された素数')
  await expect(canvas).toBeVisible()
  await expect(detail).toBeHidden()
  await page.getByRole('button', { name: '自分', exact: true }).click()
  await page.getByRole('button', { name: 'ウラムの螺旋で数を選ぶ' }).press('ArrowRight')
  await expect(detail).toContainText('調べた')
})

test('the sky fills the remaining viewport and details clear the controls at enlarged text sizes', async ({
  page,
}) => {
  requireFeatures('stats')
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({
        textSize: 140,
        cardSize: 140,
        theme: 'dark',
        accent: '#dfa733',
        highContrast: true,
        motion: false,
      }),
    ),
  )
  await page.goto('/#/math/lookup/57')
  await expect(page.getByRole('heading', { name: '合成数', exact: true })).toBeVisible()
  await page.goto('/#/stats/sky')
  const detail = page.getByRole('region', { name: '星の詳細' })
  await page.getByLabel('表示する星').selectOption('composites')
  await page.getByRole('button', { name: 'ウラムの螺旋で数を選ぶ' }).press('ArrowRight')
  await expect(detail).toContainText('最初の出会い')
  await page.evaluate(() => document.fonts.ready)
  for (const width of [360, 767, 768, 1440]) {
    await page.setViewportSize({ width, height: 820 })
    await expect
      .poll(async () => {
        const canvas = (await page.locator('.sky canvas').boundingBox())!
        const panel = (await detail.boundingBox())!
        const controls = (await page
          .getByRole('button', { name: '拡大', exact: true })
          .boundingBox())!
        return (
          canvas.x === 0 &&
          canvas.width === width &&
          canvas.y + canvas.height === 820 &&
          panel.x >= 0 &&
          panel.x + panel.width <= width &&
          panel.y >= canvas.y &&
          panel.y + panel.height <= controls.y
        )
      })
      .toBe(true)
  }
})

test('two fingers zoom around the midpoint without selecting a star', async ({ browser }) => {
  requireFeatures('stats')
  const page = await browser.newPage({ hasTouch: true, viewport: { width: 360, height: 800 } })
  try {
    await page.goto('/#/stats/sky')
    const canvas = page.locator('.sky canvas')
    await expect(canvas).toBeVisible()
    await page.evaluate(() => document.fonts.ready)
    const rect = (await canvas.boundingBox())!
    const x = rect.width / 2
    const y = rect.y + rect.height / 2
    const cdp = await page.context().newCDPSession(page)
    const fingers = (d: number) => [
      { x: x - d, y, id: 1 },
      { x: x + d, y, id: 2 },
    ]
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: fingers(40) })
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: fingers(80) })
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    const detail = page.getByRole('region', { name: '星の詳細' })
    await expect(detail).toBeHidden()
    // 19 is two squares to the left of the centre.
    await page.touchscreen.tap(x - 4 * initialView.scale, y)
    await expect(detail.getByRole('heading')).toHaveText('19')
  } finally {
    await page.close()
  }
})
