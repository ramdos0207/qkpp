import { test, expect } from '@playwright/test'
import { withPreview } from '../scripts/test-server.mjs'
import { mockTraq } from '../../scripts/contract/traq.cjs'

test.skip(process.env.QK_ISOLATE_ACCOUNTS !== '1', 'Uses isolated servers and a local traQ issuer')

test('traQ is optional and requires a configured server', async ({ page }) => {
  await page.goto('/#/user/login')
  await expect(page.getByLabel('メールアドレス')).toBeVisible()
  await expect(page.getByRole('button', { name: 'traQでログイン' })).toHaveCount(0)
  const response = await page.request.post('/api/auth/traq', { data: { action: 'login' } })
  expect((await response.json()).ok).toBe(false)
})

test('traQ consent, retry, login, logout and withdrawal', async ({ page }) => {
  const traq = await mockTraq()
  try {
    await withPreview(async (origin: string) => {
      const login = page.getByRole('button', { name: 'traQでログイン' })
      const fits = async () => {
        await page.evaluate(() => document.fonts.ready)
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
          page.viewportSize()!.width,
        )
      }
      await page.addInitScript(() => {
        localStorage.setItem(
          'qk.prefs',
          JSON.stringify({
            textSize: 140,
            cardSize: 140,
            theme: 'dark',
            accent: '#0088ee',
            highContrast: true,
          }),
        )
      })
      await page.goto(origin + '/#/user/register')
      await expect(login).toBeVisible()
      await page.locator('main').getByRole('link', { name: 'ログイン' }).click()
      for (const width of [1280, 769, 768, 767, 360]) {
        await page.setViewportSize({ width, height: 820 })
        await expect(login).toBeVisible()
        await fits()
      }
      traq.cancel = true
      await login.focus()
      await page.keyboard.press('Enter')
      await expect(page.getByRole('alert')).toContainText('traQでのログインが完了しませんでした')
      await fits()
      traq.cancel = false
      await login.click()
      await expect(page).toHaveURL(origin + '/#/user')
      await expect(page.locator('main')).toContainText('@first1')
      await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
      await page.goto(origin + '/#/user/settings')
      await expect(page.getByText('traQでログインしています。')).toBeVisible()
      await expect(page.locator('input[type="password"]')).toHaveCount(0)
      await page.getByRole('button', { name: 'ログアウト' }).click()
      await expect(page).toHaveURL(origin + '/#/')
      await page.goto(origin + '/#/user/login')
      await login.click()
      await expect(page).toHaveURL(origin + '/#/user')
      await page.goto(origin + '/#/user/settings')
      await page.getByText('退会する', { exact: true }).click()
      const withdraw = page.getByRole('button', { name: 'traQで認証して退会' })
      await expect(withdraw).toBeDisabled()
      await page.getByLabel('退会してアカウントを削除します').check()
      await fits()
      await withdraw.click()
      await expect(page).toHaveURL(origin + '/#/')
      await page.goto(origin + '/#/user')
      await expect(login).toBeVisible()
    }, traq.env)
  } finally {
    await traq.close()
  }
})
