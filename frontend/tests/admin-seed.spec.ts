import { test, expect, checkWidths } from './fixtures'
import { randomUUID } from 'node:crypto'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { withPreview } from '../scripts/test-server.mjs'

test.skip(process.env.QK_ISOLATE_ACCOUNTS !== '1', 'Uses a temporary store and an admin account')

test('only the admin can seed games and follow progress across reloads', async ({ page }) => {
  // All 55 bot games run sequentially while other Playwright workers share the CPU.
  const seedTimeout = 300_000
  test.setTimeout(test.info().timeout + seedTimeout)
  const dir = await mkdtemp(join(tmpdir(), 'qk-seed-'))
  const store = { QK_DATA: join(dir, 'seed.json') }
  const tabs = page.getByRole('navigation', { name: 'ユーザー' })
  const link = tabs.getByRole('link', { name: '初期データ' })
  const button = page.getByRole('button', { name: '初期データをシード' })
  try {
    let admin = ''
    await withPreview(async (origin: string) => {
      const response = await page.request.post(origin + '/api/session', {
        data: {
          action: 'register',
          name: '管理者',
          handle: 'staff',
          email: 'staff@example.invalid',
          password: randomUUID(),
          prefs: { theme: 'dark', textSize: 140, cardSize: 140, accent: '#0088ee' },
        },
      })
      admin = (await response.json()).data.id
      await page.goto(origin + '/#/user/admin')
      await expect(page.getByRole('main')).toContainText('管理者だけが利用できます')
      await expect(link).toHaveCount(0)
      await expect(button).toHaveCount(0)
      await page.goto('about:blank')
    }, store)
    await withPreview(
      async (origin: string) => {
        await page.goto(origin + '/#/user')
        await link.press('Enter')
        await expect(link).toHaveAttribute('aria-current', 'page')
        await expect(button).toBeEnabled()
        const main = page.getByRole('main')
        await expect(main).toContainText('合計55局')
        await expect(main).toContainText('既存のユーザーにも')
        await page.evaluate(() => document.fonts.ready)
        await checkWidths(page, [1280, 769, 768, 767, 360], 820)
        await expect(button).toBeVisible()
        await button.press('Enter')
        await expect(button).toBeDisabled()
        await expect(main.getByRole('status')).toContainText('対局中')
        await page.reload()
        await expect(main.getByRole('status')).toContainText('対局中')
        await expect(button).toBeDisabled()
        await expect(main.getByRole('status')).toHaveText('全55局を保存しました。', {
          timeout: seedTimeout,
        })
        await expect(button).toBeDisabled()
        await expect(main.getByRole('link', { name: '@epsilon' })).toHaveAttribute(
          'href',
          '#/user/epsilon',
        )
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360)
        await main.getByRole('link', { name: '対局履歴を見る' }).press('Enter')
        await expect(main).toContainText('公開対局 55局')
      },
      { ...store, QK_ADMIN_ID: admin },
    )
  } finally {
    await rm(dir, { recursive: true, force: true })
  }
})
