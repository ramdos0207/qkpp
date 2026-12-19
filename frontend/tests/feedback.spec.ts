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
        await page.getByRole('main').getByRole('link', { name: 'フィードバック一覧' }).click()
        await expect(page.getByText('フィードバックはありません。')).toBeVisible()
        await guest.addInitScript(() =>
          localStorage.setItem(
            'qk.prefs',
            JSON.stringify({ textSize: 140, cardSize: 140, theme: 'dark', accent: '#0088ee' }),
          ),
        )
        await guest.goto(origin)
        await guest
          .getByRole('contentinfo')
          .getByRole('link', { name: 'フィードバック' })
          .press('Enter')
        const field = guest.getByRole('textbox', { name: '内容' })
        const submit = guest.getByRole('button', { name: '送信する' })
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
        await expect(guest.getByRole('status')).toContainText('送信しました')
        const post = page.getByRole('article')
        await expect(post).toContainText('ゲスト')
        await expect(post.locator('p')).toHaveText(message)
        await checkWidths(page)
        for (const text of ['追記1', '追記2', '再送する内容']) {
          await guest.getByRole('button', { name: '続けて送る' }).click()
          await expect(field).toHaveValue('')
          await field.fill(text)
          await submit.click()
        }
        await expect(guest.getByRole('alert')).toContainText('1分待って')
        await expect(field).toHaveValue('再送する内容')
        await expect(post.locator('p')).toHaveText(['追記2', '追記1', message])
        await guest.goto(origin + '/#/feedback/admin')
        await expect(guest.getByRole('main')).toContainText('管理者だけが閲覧できます')
        await expect(guest.getByRole('article')).toHaveCount(0)
      },
      { ...store, QK_ADMIN_ID: admin },
    )
  } finally {
    await guest.close()
    await rm(dir, { recursive: true, force: true })
  }
})
