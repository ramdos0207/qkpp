import { test, expect } from '@playwright/test'
import { withPreview } from '../scripts/test-server.mjs'
import { mockTraq } from '../../scripts/contract/traq.cjs'
import { flags } from './features'

test.skip(process.env.QK_ISOLATE_ACCOUNTS !== '1', 'Uses isolated servers and a local traQ issuer')

const emailOptions = ['メールアドレスでログイン', 'メールアドレスで新規登録']

test('traQ is optional and requires a configured server', async ({ page }) => {
  await page.goto('/#/user/login/traq')
  await expect(page).toHaveURL('/#/user/login')
  await expect(page.getByRole('main').getByRole('button')).toHaveText(emailOptions)
  const response = await page.request.post('/api/auth/traq', { data: { action: 'login' } })
  expect((await response.json()).ok).toBe(false)
})

test('the direct link starts traQ login once and skips it for signed-in users', async ({
  page,
}) => {
  const traq = await mockTraq()
  try {
    await withPreview(async (origin: string) => {
      const direct = origin + '/#/user/login/traq'
      const starts: string[] = []
      page.on('request', (request) => {
        if (request.url() === origin + '/api/auth/traq') starts.push(request.postDataJSON().action)
      })

      traq.cancel = true
      await page.goto(direct)
      await expect(page).toHaveURL(origin + '/#/user/login/traq-error')
      await expect(page.getByRole('alert')).toContainText('traQでのログインが完了しませんでした')
      expect(starts).toEqual(['login'])

      traq.cancel = false
      await page.goto(direct)
      await expect(page).toHaveURL(origin + '/#/')
      await expect(page.getByRole('link', { name: 'First1のプロフィール' })).toBeVisible()
      await page.goto(direct)
      await expect(page).toHaveURL(origin + '/#/')
      expect(starts).toEqual(['login', 'login'])
      expect(traq.exchanges).toBe(1)
    }, traq.env)
  } finally {
    await traq.close()
  }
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
          'qk.v1.prefs',
          JSON.stringify({
            textSize: 140,
            cardSize: 140,
            theme: 'dark',
            accent: '#0088ee',
            highContrast: true,
          }),
        )
      })
      await page.goto(origin + '/#/user/login')
      const main = page.getByRole('main')
      const betaNotice = main.getByText(
        'QK++はベータ版です。ベータ版のデータは正式版に引き継がれない可能性があります',
        { exact: true },
      )
      await expect(main.getByRole('button')).toHaveText(['traQでログイン', ...emailOptions])
      await expect(main.locator('form')).toHaveCount(0)
      await expect(main).not.toContainText('初回はtraQのID')
      await login.locator('img').evaluate((img: HTMLImageElement) => img.decode())
      for (const width of [1280, 769, 768, 767, 360]) {
        await page.setViewportSize({ width, height: 820 })
        await expect(betaNotice).toBeVisible()
        await expect(login).toBeVisible()
        await fits()
      }
      traq.cancel = true
      await login.focus()
      await page.keyboard.press('Enter')
      await expect(page.getByRole('alert')).toContainText('traQでのログインが完了しませんでした')
      await fits()
      await main.getByRole('button', { name: 'メールアドレスでログイン' }).press('Enter')
      await expect(page.getByLabel('メールアドレス')).toBeVisible()
      await expect(betaNotice).toBeVisible()
      await expect(page.getByRole('alert')).toHaveCount(0)
      await expect(main).not.toContainText('今日のゲスト対局')
      await expect(login).toHaveCount(0)
      const back = main.getByRole('link', { name: 'ログイン方法の選択に戻る' })
      await back.click()
      await main.getByRole('button', { name: 'メールアドレスで新規登録' }).click()
      await expect(page).toHaveURL(origin + '/#/user/register')
      await expect(page.getByLabel('表示名', { exact: true })).toBeVisible()
      await expect(main).toContainText(
        flags.stats
          ? '今日のゲスト対局と図鑑の記録を引き継ぎます。'
          : '今日のゲスト対局の記録を引き継ぎます。',
      )
      await expect(main.getByLabel('ゲスト名')).toHaveCount(0)
      await expect(login).toHaveCount(0)
      await back.click()
      traq.cancel = false
      await login.click()
      await expect(page).toHaveURL(origin + '/#/')
      await expect(page.getByRole('button', { name: '部屋を作る' })).toBeVisible()
      await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
      await page.getByRole('link', { name: 'First1のプロフィール' }).click()
      await expect(page.locator('main')).toContainText('@first1')
      const avatar = page.locator('main .avatar')
      const image = avatar.locator('img')
      await expect(image).toHaveAttribute('src', /^\/api\/icons\//)
      await expect(image).toHaveJSProperty('naturalWidth', 128)
      expect(
        await image.evaluate((img: HTMLImageElement) => {
          const ctx = document.createElement('canvas').getContext('2d')!
          ctx.drawImage(img, 0, 0)
          return Array.from(ctx.getImageData(4, 64, 1, 1).data)
        }),
      ).toEqual([0, 0, 255, 255])
      await page.goto(origin + '/#/user/edit')
      await page.getByRole('button', { name: '画像を外す' }).click()
      await page.getByRole('button', { name: '保存', exact: true }).click()
      await expect(page).toHaveURL(origin + '/#/user')
      await expect(avatar).toHaveText('F')
      await page.goto(origin + '/#/user/settings')
      await expect(page.getByText('traQでログインしています。')).toBeVisible()
      await expect(page.locator('input[type="password"]')).toHaveCount(0)
      await page.getByRole('button', { name: 'ログアウト' }).click()
      await expect(page).toHaveURL(origin + '/#/')
      await page.goto(origin + '/#/user/login')
      await login.click()
      await expect(page).toHaveURL(origin + '/#/')
      await expect(page.locator('header .avatar')).toHaveText('F')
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
