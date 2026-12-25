import { test, expect } from './fixtures'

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
    const offline = await page.reload()
    expect(offline?.fromServiceWorker()).toBe(true)
    expect(offline?.headers()['content-security-policy']).toContain("frame-ancestors 'none'")
    expect(offline?.headers()['x-frame-options']).toBe('DENY')
    await expect(page.getByText(/オフラインです/)).toBeVisible()
    await page.getByRole('button', { name: '対局を始める' }).click()
    await page.getByRole('button', { name: '時計を開始' }).click()
    await page.getByRole('button', { name: '一時停止' }).click()
    await page.getByLabel('宣言された数または式').fill('QK')
    await page.locator('main').getByRole('button', { name: '判定する', exact: true }).click()
    await expect(page.getByRole('heading', { name: '素数', exact: true })).toBeVisible()
    await page.goto('/#/math/lookup/1001')
    await expect(page.getByRole('heading', { name: '合成数', exact: true })).toBeVisible()
    await expect(page.getByRole('button', { name: '13', exact: true }).first()).toBeVisible()
    await page.getByRole('contentinfo').getByRole('link', { name: 'OSS ライセンス' }).click()
    await page.reload()
    await page
      .locator('summary')
      .filter({ hasText: /^svelte / })
      .click()
    await expect(page.locator('details[open]')).toContainText('Svelte Contributors')
    await page.locator('summary').filter({ hasText: 'Rust standard library' }).click()
    await page.getByRole('link', { name: /Rust 標準ライブラリの著作権表示/ }).click()
    await expect(page.locator('h1')).toHaveText('Copyright notices for The Rust Standard Library')
    await page.goto('/#/learn/editor')
    await page.getByRole('button', { name: 'ここから手を試す' }).click()
    await expect(page.getByText('接続していません。通信が戻ってからお試しください。')).toBeVisible()
    await expect(page.getByRole('button', { name: 'botで1手' })).toHaveCount(0)
  } finally {
    await context.setOffline(false)
  }
})

test('venue readiness checks cache contents and repairs a missing judge module', async ({
  context,
  page,
}) => {
  test.skip(process.env.QK_PWA !== '1', 'Requires npm run build and a production preview')
  await page.goto('/#/math/live')
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready
  })
  const ready = page.getByText('オフラインでの判定に必要なファイルがすべて保存されています。')
  await expect(ready).toBeVisible()
  await expect(page.getByText('通信がない会場で使う')).toHaveCount(0)
  await expect(page.getByRole('button', { name: '保存状況を確認' })).toHaveCount(0)
  const removed = await page.evaluate(async () => {
    const names = (await caches.keys()).filter((k) => k.startsWith('qkpp-'))
    const cache = await caches.open(names[0])
    const modules = (await cache.keys()).map((request) => new URL(request.url).pathname)
    if (modules.filter((path) => path.endsWith('.wasm')).join() !== '/qk_math.wasm')
      throw Error('Only the number library should be available offline')
    if ((await cache.keys()).some((request) => new URL(request.url).pathname.startsWith('/api/')))
      throw Error('Personal data in offline cache')
    return cache.delete('/qk_math.wasm')
  })
  expect(removed).toBe(true)
  await page.reload()
  await expect(page.getByText('保存されていないファイルが1件あります。')).toBeVisible()
  await page.getByRole('button', { name: '不足分を保存' }).click()
  await expect(ready).toBeVisible()
  await context.setOffline(true)
  try {
    await page.reload()
    await expect(ready).toBeVisible()
    await page.getByRole('button', { name: '対局を始める' }).click()
    await page.getByLabel('宣言された数または式').fill('57')
    await page.locator('main').getByRole('button', { name: '判定する', exact: true }).click()
    await expect(page.getByRole('heading', { name: '合成数', exact: true })).toBeVisible()
  } finally {
    await context.setOffline(false)
  }
})
