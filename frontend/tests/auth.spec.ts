import { test, expect, checkWidths, type Page } from './fixtures'
import { withPreview } from '../scripts/test-server.mjs'
import { mockAuth } from '../../scripts/contract/auth.cjs'
import { randomUUID } from 'node:crypto'

test.skip(process.env.QK_ISOLATE_ACCOUNTS !== '1', 'Uses an isolated local authentication server')

async function submit(page: Page, name: string) {
  await Promise.all([page.waitForEvent('load'), button(page, name).click()])
}
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })

test('unconfigured providers and reset are hidden', async ({ page }) => {
  await page.goto('/#/user/login')
  await expect(page.getByRole('main').getByRole('button')).toHaveText([
    'メールアドレスでログイン',
    'メールアドレスで新規登録',
  ])
  await button(page, 'メールアドレスでログイン').click()
  await expect(page.getByText('パスワードを忘れた方')).toHaveCount(0)
})

test('disabled email registration keeps password login available', async ({ page }) => {
  await page.route('**/api/session', async (route) => {
    const response = await route.fetch()
    const json = await response.json()
    json.auth.emailRegistration = false
    await route.fulfill({ response, json })
  })
  await page.goto('/#/user/register')
  await expect(page.getByText(/メールアドレスでの新規登録はできません/)).toBeVisible()
  await expect(button(page, 'メールアドレスで新規登録')).toHaveCount(0)
  await expect(button(page, '登録する')).toHaveCount(0)
  await button(page, 'メールアドレスでログイン').click()
  await expect(page.getByLabel('パスワード', { exact: true })).toBeVisible()
})

test('Google consent, reauthentication, X linking, unlinking and withdrawal', async ({ page }) => {
  const mock = await mockAuth()
  try {
    await withPreview(async (origin: string) => {
      await page.goto(origin + '/#/user/login')
      const google = button(page, 'Googleでログイン')
      await expect(google).toBeVisible()
      await checkWidths(page, [360, 767, 768, 769, 1280])
      mock.cancel = true
      await google.click()
      await expect(page.getByRole('alert')).toContainText('ログインが完了しませんでした')
      mock.cancel = false
      await google.click()
      await expect(page).toHaveURL(origin + '/#/')
      await page.goto(origin + '/#/user/settings')
      const uid = await page.locator('main code').innerText()
      await expect(button(page, 'Googleの連携を解除')).toBeDisabled()
      await expect(button(page, 'Xと連携')).toBeDisabled()
      await checkWidths(page)
      await button(page, 'Googleで本人確認').click()
      await expect(button(page, 'Xと連携')).toBeEnabled()
      await button(page, 'Xと連携').click()
      await expect(button(page, 'Xの連携を解除')).toBeVisible()
      await submit(page, 'ログアウト')
      await expect(page).toHaveURL(origin + '/#/')
      await page.goto(origin + '/#/user/login')
      await button(page, 'Xでログイン').click()
      await expect(page).toHaveURL(origin + '/#/')
      await page.goto(origin + '/#/user/settings')
      await expect(page.locator('main code')).toHaveText(uid)
      await button(page, 'Xで本人確認').click()
      await submit(page, 'Googleの連携を解除')
      await expect(button(page, 'Googleと連携')).toBeVisible()
      await page.getByText('退会する', { exact: true }).click()
      await page.getByLabel('退会してアカウントを削除します').check()
      await button(page, 'Xで認証して退会').click()
      await expect(page).toHaveURL(origin + '/#/')
      await expect(page.locator('header')).toContainText('ログイン')
    }, mock.env)
  } finally {
    await mock.close()
  }
})

test('email code verifies registration, email changes and password recovery', async ({ page }) => {
  const mock = await mockAuth()
  const password = randomUUID()
  const updated = randomUUID()
  const input = (name: string) => page.getByLabel(name, { exact: true })
  async function verify(email: string) {
    await input('メールアドレス').fill(email)
    mock.mail.length = 0
    await button(page, '確認コードを送信').click()
    await expect.poll(() => mock.code(email)).toBeTruthy()
    await input('確認コード').fill(mock.code(email))
  }
  try {
    await withPreview(async (origin: string) => {
      await page.goto(origin + '/#/user/register')
      await input('ユーザーID').fill('member1')
      await input('表示名').fill('一般会員')
      await verify('one@example.invalid')
      await input('パスワード').fill(password)
      await checkWidths(page)
      await submit(page, '登録する')
      await expect(page).toHaveURL(origin + '/#/user')
      await page.goto(origin + '/#/user/settings')
      await expect(page.getByText('確認済みです。')).toBeVisible()
      await input('現在のパスワード').fill(password)
      const next = 'two@example.invalid'
      await verify(next)
      await submit(page, '変更を保存')
      await expect(page).toHaveURL(origin + '/#/user')
      await page.goto(origin + '/#/user/settings')
      await submit(page, 'ログアウト')
      await expect(page).toHaveURL(origin + '/#/')
      await page.goto(origin + '/#/user/login/email')
      await page.getByText('パスワードを忘れた方').click()
      await expect(page.getByRole('heading', { name: 'パスワードの再設定' })).toBeVisible()
      await verify(next)
      await input('新しいパスワード').fill(updated)
      await submit(page, 'パスワードを再設定')
      await expect(page.getByText(/パスワードを再設定しました/)).toBeVisible()
      await input('メールアドレス').fill(next)
      await input('パスワード').fill(updated)
      await button(page, 'ログイン').click()
      await expect(page.locator('header')).toContainText('一般会員')
    }, mock.env)
  } finally {
    await mock.close()
  }
})

test('Google users can add a verified password login and keep it after unlinking', async ({
  page,
}) => {
  const mock = await mockAuth()
  mock.env.QK_X_CLIENT_ID = mock.env.QK_X_CLIENT_SECRET = ''
  await page.addInitScript(() =>
    localStorage.setItem('qk.v1.prefs', JSON.stringify({ textSize: 140, theme: 'dark' })),
  )
  const email = 'player@example.invalid'
  const password = randomUUID()
  try {
    await withPreview(async (origin: string) => {
      await page.goto(origin + '/#/user/login')
      await expect(button(page, 'Googleでログイン')).toBeVisible()
      await expect(button(page, 'Xでログイン')).toHaveCount(0)
      await button(page, 'Googleでログイン').click()
      await expect(page).toHaveURL(origin + '/#/')
      await page.goto(origin + '/#/user/settings')
      const uid = await page.locator('main code').innerText()
      await expect(button(page, '変更を保存')).toBeDisabled()
      await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
      await checkWidths(page, [360, 767, 768, 769, 1280])
      await button(page, 'Googleで本人確認').press('Enter')
      await expect(button(page, '変更を保存')).toBeEnabled()
      await page.getByLabel('メールアドレス', { exact: true }).fill(email)
      await button(page, '確認コードを送信').press('Enter')
      await expect.poll(() => mock.code(email)).toBeTruthy()
      await page.getByLabel('確認コード', { exact: true }).fill(mock.code(email))
      await page.getByLabel('新しいパスワード', { exact: true }).fill(password)
      await submit(page, '変更を保存')
      await page.goto(origin + '/#/user/settings')
      await page.getByLabel('現在のパスワード').fill(password)
      await submit(page, 'Googleの連携を解除')
      await expect(button(page, 'Googleと連携')).toBeVisible()
      await expect
        .poll(() => mock.mail.some((m: { subject: string }) => m.subject.includes('連携を解除')))
        .toBe(true)
      await submit(page, 'ログアウト')
      await page.goto(origin + '/#/user/login/email')
      await page.getByLabel('メールアドレス', { exact: true }).fill(email)
      await page.getByLabel('パスワード', { exact: true }).fill(password)
      await submit(page, 'ログイン')
      await page.goto(origin + '/#/user/settings')
      await expect(page.locator('main code')).toHaveText(uid)
    }, mock.env)
  } finally {
    await mock.close()
  }
})
