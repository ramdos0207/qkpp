import { requireFeatures } from './features'
import { test, expect } from '@playwright/test'

test('an unresponsive open socket is replaced without repeating a submitted room creation', async ({
  page,
}) => {
  let sockets = 0
  let creates = 0
  let received = false
  await page.routeWebSocket('**/api/ws', (route) => {
    const server = route.connectToServer()
    const first = ++sockets === 1
    let lost: number | undefined
    route.onMessage((frame) => {
      if (typeof frame === 'string') {
        const request = JSON.parse(frame)
        if (request.op === 'play.create') {
          creates++
          if (first) lost = request.id
        }
      }
      server.send(frame)
    })
    server.onMessage((frame) => {
      if (lost === undefined) route.send(frame)
      else if (typeof frame === 'string' && JSON.parse(frame).id === lost) received = true
    })
  })
  await page.goto('/')
  await page.getByRole('button', { name: '部屋を作る' }).click()
  await expect.poll(() => received).toBe(true)
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
  const resume = page.locator('main .room').getByRole('button', { name: '戻る', exact: true })
  await expect(resume).toBeEnabled({ timeout: 16000 })
  expect(sockets).toBe(2)
  expect(creates).toBe(1)
  await resume.click()
  await expect(page.getByRole('button', { name: '設定を変更' })).toBeEnabled()
  await page.getByRole('button', { name: '退室', exact: true }).click()
})

test('a disconnected book explains why it is waiting and refreshes when back online', async ({
  page,
  context,
}) => {
  requireFeatures('stats')
  test.skip(process.env.QK_PWA !== '1', 'Requires an offline preview')
  await page.goto('/')
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready
  })
  await context.setOffline(true)
  try {
    await page.goto('/#/stats/book')
    await page.reload()
    await expect(page.locator('main')).toContainText('接続が戻ると自動で読み込みます。')
  } finally {
    await context.setOffline(false)
  }
  await expect(page.locator('main')).toContainText('記録はまだありません。')
  await expect(page.getByText('接続が戻ると自動で読み込みます。')).not.toBeVisible()
})
