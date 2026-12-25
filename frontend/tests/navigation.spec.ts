import { expect, test } from './fixtures'

test('the app blocks inline scripts and same-origin framing', async ({ page }) => {
  const response = await page.goto('/')
  expect(response?.headers()['x-frame-options']).toBe('DENY')
  expect(response?.headers()['content-security-policy']).toContain("frame-ancestors 'none'")
  await expect(page.locator('main')).toBeVisible()
  const ran = await page.evaluate(() => {
    const script = document.createElement('script')
    script.textContent = 'document.body.dataset.inline = "ran"'
    document.body.append(script)
    return document.body.dataset.inline
  })
  expect(ran).toBeUndefined()

  // Use a parent without frame-src restrictions to exercise the child's policy.
  await page.route('**/parent.html', (route) =>
    route.fulfill({ contentType: 'text/html', body: '<iframe src="/"></iframe>' }),
  )
  await page.goto('/parent.html')
  expect(
    await page
      .locator('iframe')
      .evaluate((frame: HTMLIFrameElement) => frame.contentDocument === null),
  ).toBe(true)
})

test('header links reveal one list at a time and still open the section on click', async ({
  page,
}) => {
  await page.goto('/')
  const header = page.locator('header')
  const list = header.getByRole('list')
  const link = (name: string) => header.getByRole('link', { name, exact: true })
  const playLinks = ['大会', '対局履歴', 'ルールとプリセット', 'bot編集']
  for (const [name, children] of Object.entries({
    プレイ: playLinks,
    素数判定: ['素数判定', '手札から探す', '対局支援'],
    統計: ['図鑑', '夜空', '成績・戦術', 'ランキング', '実績', '段級位'],
    学習: ['遊び方', '詰め問題', '局面エディタ', '一人で遊ぶ'],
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
  await cards.getByRole('link', { name: '対局履歴' }).click()
  await expect(page).toHaveURL(/#\/history$/)
  await expect(page.getByRole('heading', { name: '対局履歴', exact: true })).toBeVisible()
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

test('the guide link in the footer leaves all main menu links unselected', async ({ page }) => {
  await page.goto('/')
  const menu = page.getByRole('navigation', { name: 'メインメニュー' })
  const current = menu.locator('[aria-current="page"]')
  await expect(current).toHaveText('ホーム')
  const footer = page.getByRole('navigation', { name: '関連ページ' })
  await expect(footer.getByRole('link')).toHaveText(['使い方', 'OSS ライセンス'])
  await expect(footer.getByRole('button', { name: 'フィードバック' })).toBeVisible()
  await footer.getByRole('link', { name: '使い方' }).click()
  await expect(page).toHaveURL('/#/guide')
  await expect(current).toHaveCount(0)
})

test('OSS notices open from home and can be filtered by package or license', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 760 })
  await page.addInitScript(() =>
    localStorage.setItem('qk.v1.prefs', JSON.stringify({ textSize: 140, theme: 'dark' })),
  )
  await page.goto('/')
  await page.getByRole('contentinfo').getByRole('link', { name: 'OSS ライセンス' }).press('Enter')
  await expect(page).toHaveURL('/#/licenses')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect(page).toHaveTitle('OSS ライセンス | QK++')
  const search = page.getByRole('searchbox', { name: '名前・ライセンスで絞り込む' })
  await expect(page.locator('details[open]')).toHaveCount(0)
  for (const [name, text] of [
    ['@lucide/svelte', 'Cole Bemis'],
    ['@fontsource/ibm-plex-sans-jp', 'Copyright 2018 IBM Corp.'],
    ['qrcode-generator', 'Kazuhiko Arase'],
    ['traQ ロゴ', '東京工業大学デジタル創作同好会traP'],
    ['num-bigint', 'The Rust Project Developers'],
    ['AssemblyScript', 'Daniel Wirtz'],
    ['webpki-roots', 'Community Data License Agreement'],
  ]) {
    await search.fill(name.toUpperCase())
    const item = page.locator('details')
    await expect(item).toHaveCount(1)
    await item.locator('summary').press('Enter')
    await expect(item.locator('pre').filter({ hasText: text }).first()).toBeVisible()
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  }
  await search.fill('OFL-1.1')
  await expect(page.locator('summary')).toHaveCount(2)
  await search.fill('nonexistent-package')
  await expect(
    page.getByRole('status').filter({ hasText: '該当する項目がありません' }),
  ).toBeVisible()
  await page.getByRole('link', { name: 'ホームに戻る' }).click()
  await expect(page).toHaveURL('/#/')
})

test('searching for a first prime finds the book and its recording rules', async ({ page }) => {
  await page.goto('/')
  await page.keyboard.press('Control+k')
  const finder = page.getByRole('dialog', { name: '機能を探す' })
  await finder.getByRole('searchbox').fill('初めて出した素数')
  await expect(finder.getByRole('link', { name: /素数図鑑/ })).toHaveAttribute(
    'href',
    '#/stats/book',
  )
  await finder.getByRole('link', { name: /図鑑に記録される条件/ }).press('Enter')
  await expect(page.getByRole('heading', { name: '「実戦で出した素数」とは？' })).toBeVisible()
  await expect(page.locator('main')).toContainText('「初めて出した素数」')
})

test('saved prime charts share one shortcut and old URLs select their card limit', async ({
  page,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({ homeLinks: 'stats/pairs,stats/triples,stats/quads' }),
    ),
  )
  await page.goto('/')
  const shortcuts = page.getByRole('navigation', { name: 'よく使う機能' })
  await expect(shortcuts.getByRole('link', { name: '素数の早見表' })).toHaveAttribute(
    'href',
    '#/stats/primes',
  )
  for (const [i, slug] of ['pairs', 'triples', 'quads'].entries()) {
    await page.goto('/#/stats/' + slug)
    const group = page.getByRole('group', { name: '早見表の枚数' })
    await expect(group.getByRole('button')).toHaveCount(3)
    await expect(group.getByRole('button', { pressed: true })).toContainText(i + 2 + '枚以下の素数')
  }
})

test('bot SDK keeps the guide tabs available', async ({ page }) => {
  await page.goto('/#/guide')
  const tabs = page.getByRole('navigation', { name: '使い方を選ぶ' })
  const current = tabs.locator('[aria-current="page"]')
  await tabs.getByRole('link', { name: 'bot SDK' }).press('Enter')
  await expect(page).toHaveTitle('bot SDK | QK++')
  await expect(page.getByRole('heading', { name: 'bot SDK' })).toBeVisible()
  await expect(current).toHaveText('bot SDK')
  await tabs.getByRole('link', { name: '対局を始める' }).press('Enter')
  await expect(current).toHaveText('対局を始める')
  await expect(page.getByRole('heading', { name: '最初の1局' })).toBeVisible()
})

test('home shortcuts and finder results open feedback over the current page', async ({ page }) => {
  await page.addInitScript(() =>
    localStorage.setItem('qk.v1.prefs', JSON.stringify({ homeLinks: 'feedback,events' })),
  )
  await page.goto('/')
  const input = page.getByRole('textbox', { name: '数字または札' })
  await input.fill('QK')
  const shortcut = page
    .getByRole('navigation', { name: 'よく使う機能' })
    .getByRole('button', { name: 'フィードバック' })
  const dialog = page.getByRole('dialog', { name: 'フィードバック' })
  await shortcut.click()
  await expect(dialog.getByRole('textbox', { name: '内容' })).toBeFocused()
  await page.mouse.click(4, 4)
  await expect(dialog).toBeHidden()
  await expect(shortcut).toBeFocused()
  await page.keyboard.press('Control+k')
  const finder = page.getByRole('dialog', { name: '機能を探す' })
  const search = finder.getByRole('searchbox')
  await search.fill('不具合')
  await search.press('Enter')
  await expect(finder).toBeHidden()
  await expect(dialog).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(dialog).toBeHidden()
  await expect(page).toHaveURL('/')
  await expect(input).toHaveValue('QK')
})

test('a bookmarked feedback URL opens the dialog over home', async ({ page }) => {
  await page.goto('/#/feedback')
  const dialog = page.getByRole('dialog', { name: 'フィードバック' })
  await dialog.getByRole('button', { name: '閉じる' }).click()
  await expect(dialog).toBeHidden()
  await expect(page).toHaveURL('/#/')
  await expect(page.getByRole('heading', { name: '素数大富豪', exact: true })).toBeVisible()
})

test('keyboard users can enter and dismiss a section list', async ({ page }) => {
  await page.setViewportSize({ width: 768, height: 800 })
  await page.goto('/')
  const nav = page.getByRole('navigation', { name: 'メインメニュー' })
  const learn = nav.getByRole('link', { name: '学習', exact: true })
  await learn.focus()
  await expect(learn).toHaveAttribute('aria-expanded', 'true')
  await page.keyboard.press('Tab')
  await expect(nav.getByRole('link', { name: '遊び方', exact: true })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(learn).toBeFocused()
  await expect(learn).toHaveAttribute('aria-expanded', 'false')
  await page.keyboard.press('ArrowDown')
  await expect(nav.getByRole('link', { name: '遊び方' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/learn\/tutorial$/)
  await expect(nav.getByRole('list')).toHaveCount(0)
})

test('the learning home links to each activity without a shared tab bar', async ({ page }) => {
  await page.goto('/#/learn')
  const main = page.getByRole('main')
  const cards = main.getByRole('navigation', { name: '学習', exact: true })
  const learn = page.getByRole('banner').getByRole('link', { name: '学習', exact: true })
  await expect(main.getByRole('heading', { name: '今日の学習' })).toBeVisible()
  await expect(main.getByRole('heading', { name: '今日の詰め' })).toBeVisible()
  await expect(main.getByText(/自分のレート/)).toBeVisible()
  await expect(main.getByText(/問題レート/)).toHaveCount(1)
  await expect(cards.getByRole('link')).toHaveCount(4)
  for (const [name, path] of [
    ['遊び方', 'tutorial'],
    ['詰め問題', 'puzzles'],
    ['局面エディタ', 'editor'],
    ['一人で遊ぶ', 'solo'],
  ]) {
    await cards.getByRole('link', { name }).click()
    await expect(page).toHaveURL(new RegExp('#/learn/' + path + '$'))
    await expect(cards).toHaveCount(0)
    await expect(main.getByRole('link', { name: '今日の学習へ' })).toHaveCount(0)
    await learn.press('Enter')
    await expect(cards).toBeVisible()
  }
})

test('the touch menu includes the same destinations with enlarged text', async ({ browser }) => {
  const page = await browser.newPage({ hasTouch: true, viewport: { width: 360, height: 800 } })
  try {
    await page.addInitScript(() =>
      localStorage.setItem(
        'qk.v1.prefs',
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
      await expect(menu.getByRole('link', { name: '局面エディタ' })).toHaveAttribute(
        'href',
        '#/learn/editor',
      )
      await menu.getByRole('link', { name: '一人で遊ぶ' }).tap()
      await expect(menu).toHaveCount(0)
      await expect(page.getByRole('heading', { name: 'botと対局' })).toBeVisible()
      await page.getByRole('button', { name: 'メニューを開く' }).tap()
      await menu.getByRole('link', { name: '学習', exact: true }).tap()
      await expect(page.getByRole('heading', { name: '今日の学習' })).toBeVisible()
    }
  } finally {
    await page.close()
  }
})
