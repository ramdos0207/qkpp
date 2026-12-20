import { test, expect, type Page } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { withPreview } from '../scripts/test-server.mjs'

test.skip(process.env.QK_ISOLATE_ACCOUNTS !== '1', 'Uses a temporary store and an admin account')

async function checkWidths(page: Page) {
  await page.evaluate(() => document.fonts.ready)
  for (const width of [1280, 769, 768, 767, 360]) {
    await page.setViewportSize({ width, height: 820 })
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
    for (const dialog of await page.getByRole('dialog').all()) {
      expect(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
    }
  }
}

test('a guest sends feedback from the footer and only the admin can read it', async ({
  page,
  browser,
}) => {
  const dir = await mkdtemp(join(tmpdir(), 'qk-feedback-'))
  const store = { QK_DATA: join(dir, 'feedback.json') }
  const guest = await browser.newPage()
  try {
    // Restart with the new account's internal ID, just as a deployment would.
    let admin = ''
    await withPreview(async (origin: string) => {
      const response = await page.request.post(origin + '/api/session', {
        data: {
          action: 'register',
          name: '管理者',
          handle: 'staff',
          email: 'staff@example.invalid',
          password: randomUUID(),
        },
      })
      admin = (await response.json()).data.id
    }, store)
    await withPreview(
      async (origin: string) => {
        await page.goto(origin + '/#/user')
        const tabs = page.getByRole('navigation', { name: 'ユーザー' })
        const current = tabs.locator('[aria-current="page"]')
        await tabs.getByRole('link', { name: 'フィードバック一覧' }).click()
        await expect(page.getByText('フィードバックはありません。')).toBeVisible()
        await expect(current).toHaveText('フィードバック一覧')
        await expect(tabs.getByRole('link', { name: '通報管理' })).toHaveCount(0)
        await page.getByRole('button', { name: '送信フォームを開く' }).click()
        const adminDialog = page.getByRole('dialog', { name: 'フィードバック' })
        await expect(adminDialog).toContainText('@staff')
        await page.keyboard.press('Escape')
        await expect(adminDialog).toBeHidden()
        await expect(page).toHaveURL(origin + '/#/feedback/admin')
        await guest.addInitScript(() =>
          localStorage.setItem(
            'qk.v1.prefs',
            JSON.stringify({ textSize: 140, cardSize: 140, theme: 'dark', accent: '#0088ee' }),
          ),
        )
        await guest.goto(origin + '/#/math')
        const input = guest.getByRole('textbox', { name: '数または式' })
        await input.fill('6=')
        const open = guest.getByRole('contentinfo').getByRole('button', { name: 'フィードバック' })
        await open.press('Enter')
        const dialog = guest.getByRole('dialog', { name: 'フィードバック' })
        const field = dialog.getByRole('textbox', { name: '内容' })
        const submit = dialog.getByRole('button', { name: '送信する' })
        await expect(field).toBeFocused()
        await expect(guest).toHaveURL(origin + '/#/math')
        await expect(guest.getByRole('link', { name: 'フィードバック一覧' })).toHaveCount(0)
        await field.fill('  \n ')
        await expect(submit).toBeDisabled()
        await field.fill('あ'.repeat(2001))
        await expect(guest.getByRole('alert')).toContainText('2000文字以内')
        await expect(submit).toBeDisabled()
        const message = '対局中の表示について\n<b>手札</b> ' + '1'.repeat(120)
        await field.fill(message)
        await checkWidths(guest)
        await field.press('Tab')
        await expect(submit).toBeFocused()
        await guest.keyboard.press('Enter')
        await expect(dialog.getByRole('status')).toContainText('送信しました')
        await expect(dialog.getByRole('button', { name: '閉じる' })).toBeFocused()
        await guest.keyboard.press('Enter')
        await expect(dialog).toBeHidden()
        await expect(open).toBeFocused()
        await expect(guest).toHaveURL(origin + '/#/math')
        await expect(input).toHaveValue('6=')
        const post = page.getByRole('article')
        await expect(post).toContainText('ゲスト')
        await expect(post.locator('p')).toHaveText(message)
        await checkWidths(page)
        await open.scrollIntoViewIfNeeded()
        const scroll = await guest.evaluate(() => scrollY)
        await open.click()
        for (const [i, text] of ['追記1', '追記2', '再送する内容'].entries()) {
          if (i) await dialog.getByRole('button', { name: '続けて送る' }).click()
          await expect(field).toBeFocused()
          await expect(field).toHaveValue('')
          await field.fill(text)
          await submit.click()
        }
        await expect(guest.getByRole('alert')).toContainText('1分待って')
        await expect(field).toHaveValue('再送する内容')
        await dialog.getByRole('button', { name: '閉じる' }).click()
        await expect(dialog).toBeHidden()
        expect(await guest.evaluate(() => scrollY)).toBe(scroll)
        await expect(input).toHaveValue('6=')
        await expect(post.locator('p')).toHaveText(['追記2', '追記1', message])
        await tabs.getByRole('link', { name: 'プロフィール' }).press('Enter')
        await expect(current).toHaveText('プロフィール')
        await guest.goto(origin + '/#/feedback/admin')
        await expect(guest.getByRole('main')).toContainText('管理者だけが閲覧できます')
        await expect(guest.getByRole('link', { name: 'フィードバック一覧' })).toHaveCount(0)
        await expect(guest.getByRole('article')).toHaveCount(0)
      },
      { ...store, QK_ADMIN_ID: admin },
    )
  } finally {
    await guest.close()
    await rm(dir, { recursive: true, force: true })
  }
})
