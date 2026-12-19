import { expect, test } from '@playwright/test'

test('header links reveal one list at a time and still open the section on click', async ({
  page,
}) => {
  await page.goto('/')
  const header = page.locator('header')
  const list = header.getByRole('list')
  const link = (name: string) => header.getByRole('link', { name, exact: true })
  const playLinks = ['大会', '対戦履歴', 'ルールとプリセット', 'bot編集']
  for (const [name, children] of Object.entries({
    プレイ: playLinks,
    素数判定: ['素数判定', '手札から探す', '対局支援', '取り込む'],
    統計: ['図鑑', '夜空', '成績・戦術', 'ランキング', '実績', '段級位'],
    学習: ['はじめる', '解く', '作る', '一人で遊ぶ'],
    ログイン: ['新規登録'],
  })) {
    await link(name).hover()
    await expect(list).toHaveCount(1)
    await expect(list.getByRole('link')).toHaveText(children)
  }
  await link('設定').hover()
  await expect(link('表示の設定')).toHaveAttribute('href', '#/settings/display')
  await link('ホーム').hover()
  await expect(link('ホーム')).not.toHaveAttribute('aria-expanded')
  await expect(list).toHaveCount(0)
  await link('プレイ').click()
  const cards = page.getByRole('navigation', { name: 'プレイ' })
  await expect(cards.getByRole('link')).toHaveText(playLinks)
  await expect(cards.getByRole('link', { name: 'bot編集' })).toHaveAttribute('href', '#/bots')
  const lobby = page.getByRole('heading', { name: '対局ロビー' })
  await expect(lobby).toBeVisible()
  const box = (await cards.boundingBox())!
  expect(box.y + box.height).toBeLessThan((await lobby.boundingBox())!.y)
  await expect(list).toHaveCount(0)
  await cards.getByRole('link', { name: '対戦履歴' }).click()
  await expect(page).toHaveURL(/#\/history$/)
  await expect(page.getByRole('heading', { name: '対戦履歴', exact: true })).toBeVisible()
})

test('home shows the room count and the lobby shows the online count', async ({ page }) => {
  await page.goto('/')
  const main = page.getByRole('main')
  const online = main.getByText(/^オンライン\s*\d+人$/)
  await expect(main.getByText(/^\d+室$/)).toBeVisible()
  await expect(online).toHaveCount(0)
  await main.getByRole('link', { name: 'ロビーを開く' }).click()
  await expect(online).toBeVisible()
})

test('footer pages leave all main menu links unselected', async ({ page }) => {
  await page.goto('/')
  const menu = page.getByRole('navigation', { name: 'メインメニュー' })
  const current = menu.locator('[aria-current="page"]')
  await expect(current).toHaveText('ホーム')
  const footer = page.getByRole('navigation', { name: '関連ページ' })
  const pages = { 使い方: 'guide', フィードバック: 'feedback' }
  await expect(footer.getByRole('link')).toHaveText(Object.keys(pages))
  for (const [name, path] of Object.entries(pages)) {
    await footer.getByRole('link', { name }).click()
    await expect(page).toHaveURL('/#/' + path)
    await expect(current).toHaveCount(0)
  }
})

test('keyboard users can enter and dismiss a section list', async ({ page }) => {
  await page.setViewportSize({ width: 768, height: 800 })
  await page.goto('/')
  const nav = page.getByRole('navigation', { name: 'メインメニュー' })
  const learn = nav.getByRole('link', { name: '学習', exact: true })
  await learn.focus()
  await expect(learn).toHaveAttribute('aria-expanded', 'true')
  await page.keyboard.press('Tab')
  await expect(nav.getByRole('link', { name: 'はじめる', exact: true })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(learn).toBeFocused()
  await expect(learn).toHaveAttribute('aria-expanded', 'false')
  await page.keyboard.press('ArrowDown')
  await expect(nav.getByRole('link', { name: 'はじめる' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/learn\/tutorial$/)
  await expect(nav.getByRole('list')).toHaveCount(0)
})

test('the learning home links to each activity without a shared tab bar', async ({ page }) => {
  await page.goto('/#/learn')
  const main = page.getByRole('main')
  const cards = main.getByRole('navigation', { name: '学習', exact: true })
  await expect(main.getByRole('heading', { name: '今日の学習' })).toBeVisible()
  await expect(main.getByRole('heading', { name: '今日の詰め' })).toBeVisible()
  await expect(cards.getByRole('link')).toHaveCount(4)
  for (const [name, path] of [
    ['はじめる', 'tutorial'],
    ['解く', 'puzzles'],
    ['作る', 'editor'],
    ['一人で遊ぶ', 'solo'],
  ]) {
    await cards.getByRole('link', { name }).click()
    await expect(page).toHaveURL(new RegExp('#/learn/' + path + '$'))
    await expect(cards).toHaveCount(0)
    await main.getByRole('link', { name: '今日の学習へ' }).click()
    await expect(cards).toBeVisible()
  }
})

test('the touch menu includes the same destinations with enlarged text', async ({ browser }) => {
  const page = await browser.newPage({ hasTouch: true, viewport: { width: 360, height: 800 } })
  try {
    await page.addInitScript(() =>
      localStorage.setItem(
        'qk.prefs',
        JSON.stringify({ textSize: 140, cardSize: 140, theme: 'dark' }),
      ),
    )
    await page.goto('/')
    const menu = page.getByRole('navigation', { name: 'メニュー', exact: true })
    for (const width of [360, 767, 769]) {
      await page.setViewportSize({ width, height: 800 })
      await page.getByRole('button', { name: 'メニューを開く' }).tap()
      await expect(menu.getByRole('link', { name: 'bot編集' })).toHaveAttribute('href', '#/bots')
      await expect(menu.getByRole('link', { name: '部屋テンプレート' })).toHaveCount(0)
      await expect(menu.getByRole('link', { name: '使い方' })).toHaveCount(0)
      await expect(page.locator('footer').getByText('使い方')).toBeVisible()
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
      await menu.getByRole('link', { name: '一人で遊ぶ' }).tap()
      await expect(menu).toHaveCount(0)
      await expect(page.getByRole('heading', { name: 'botと対局' })).toBeVisible()
      await page.getByRole('link', { name: '今日の学習へ' }).tap()
      await expect(page.getByRole('heading', { name: '今日の学習' })).toBeVisible()
    }
  } finally {
    await page.close()
  }
})
