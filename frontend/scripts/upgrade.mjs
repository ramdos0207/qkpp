// Run against a throwaway local deployment. Keep an old client open while
// changing builds, just as a host might during a long tournament.
import { strict as assert } from 'node:assert'
import { createInterface } from 'node:readline/promises'
import { chromium, expect } from '@playwright/test'

const baseURL = new URL(process.env.QK_URL || 'http://127.0.0.1:8081')
assert(['localhost', '127.0.0.1'].includes(baseURL.hostname))
const cli = createInterface({ input: process.stdin, output: process.stdout })
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH || undefined })
try {
  const context = await browser.newContext({ baseURL: baseURL.origin, locale: 'ja-JP' })
  const host = await context.newPage()
  host.setDefaultTimeout(15000)
  const button = (page, name) => page.getByRole('button', { name, exact: true })

  let sockets = 0
  host.on('websocket', () => sockets++)
  await host.goto('/')
  await button(host, '部屋を作る').click()
  await button(host, '設定を変更').waitFor()
  await host.waitForFunction(() => Boolean(navigator.serviceWorker.controller))
  const room = host.url()
  const first = sockets
  const original = await host.evaluate(() => caches.keys())

  async function saveSettings() {
    await button(host, '設定を変更').click()
    const config = host.locator('#config-title')
    await config.waitFor()
    await button(host, '設定を保存').click()
    await config.waitFor({ state: 'hidden' })
    await button(host, '設定を変更').waitFor()
  }
  await saveSettings()
  await cli.question(
    'テスト用サーバーを別のフロントエンドに更新し、起動後にEnterを押してください。',
  )
  await expect.poll(() => sockets, { timeout: 45000 }).toBeGreaterThan(first)
  await expect(host.locator('.connection')).toHaveCount(0, { timeout: 45000 })
  await saveSettings()
  console.log('旧画面から再接続し、ホストとして設定を保存できました。')
  await host.evaluate(async () => {
    const registration = await navigator.serviceWorker.ready
    await registration.update()
  })
  await host.waitForFunction(
    async () => Boolean((await navigator.serviceWorker.ready).waiting),
    undefined,
    { timeout: 45000 },
  )
  const before = await host.evaluate(() => caches.keys())
  await host.close()

  const client = await context.newPage()
  await client.goto(room)
  await button(client, '設定を変更').waitFor()
  await client.waitForFunction(
    async () => (await caches.keys()).filter((key) => key.startsWith('qkpp-')).length === 1,
  )
  const after = await client.evaluate(() => caches.keys())
  assert(
    after.some((key) => key.startsWith('qkpp-') && before.includes(key) && !original.includes(key)),
  )
  assert(before.filter((key) => key.startsWith('qkpp-')).length >= 2)
  await button(client, '退室').click()
  await client.waitForURL('**/#/play')
  await client.goto('/#/math/live')
  await client.getByText('通信がない会場で使う').click()
  await expect(client.getByText('必要なファイルはすべて保存されています。')).toBeVisible({
    timeout: 12000,
  })
  await context.setOffline(true)
  await client.reload()
  await button(client, '対局を始める').click()
  await client.getByLabel('宣言された数または式').fill('QK')
  await button(client, '判定する').click()
  await expect(client.getByRole('heading', { name: '素数', exact: true })).toBeVisible()
  console.log('新しい版でホストとして同じ部屋に復帰し、退室とオフライン判定ができました。')
} finally {
  cli.close()
  await browser.close()
}
