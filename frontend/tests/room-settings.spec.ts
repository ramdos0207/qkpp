import { expect, test, type Page } from './fixtures'
import AxeBuilder from '@axe-core/playwright'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const settings = (page: Page) => page.getByRole('dialog', { name: '部屋の設定', exact: true })
// The closed rule guide also contains the preset name.
const doubtLabel = (viewer: Page) =>
  viewer.getByText('ダウト（1枚出し・順番に確認）', { exact: true }).filter({ visible: true })

async function openRoom(page: Page) {
  await page.goto('/#/play')
  await button(page, '部屋を作る').click()
  await button(page, '設定を変更').click()
  await expect(settings(page)).toBeVisible()
}

async function saveTemplate(page: Page, name: string) {
  await expect(page.getByLabel('テンプレート名')).toBeVisible()
  await page.getByLabel('テンプレート名').fill(name)
  await button(page, '保存').click()
  await expect(page.getByText('「' + name + '」を保存しました。', { exact: false })).toBeVisible()
}

async function fits(page: Page) {
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 800 })
    const overflow = await page
      .locator('dialog[open]')
      .evaluate((modal) =>
        [modal, ...modal.querySelectorAll('div, section, article, h2, button')]
          .filter((el) => el.clientWidth && el.scrollWidth > el.clientWidth + 1)
          .map((el) => el.className),
      )
    expect(overflow, 'width ' + width).toEqual([])
  }
}

test('choosing a local preset, reusing its rules with a guest and switching back to official', async ({
  page,
  browser,
}) => {
  const writes: { op: string; data: { ruleTemplate?: string } }[] = []
  page.on('websocket', (socket) =>
    socket.on('framesent', ({ payload }) => {
      const message = JSON.parse(String(payload))
      if (['play.config', 'play.applyTemplate', 'rules.build', 'rules.save'].includes(message.op))
        writes.push(message)
    }),
  )
  await page.goto('/#/rules/compose/doubt')
  await button(page, 'ファイル').click()
  await button(page, 'この端末に下書き保存').click()
  await openRoom(page)
  const room = settings(page)
  const title = room.getByLabel('部屋名')
  await title.fill('自作を試す')
  await button(page, '30秒').click()
  await button(page, '自作・公開から選ぶ').click()
  await button(page, '下書きを使う').click()
  await expect(room).toContainText('ダウト')
  await expect(room.getByLabel('レート戦')).toBeDisabled()
  await expect(button(page, '保存前に試す')).toBeHidden()
  await expect(button(page, 'ルールを調整')).toBeHidden()
  await button(page, 'ルールを1つ戻す').click()
  await expect(room.getByLabel('公式プリセット')).toHaveValue('standard')
  await button(page, 'ルールの変更をやり直す').click()
  await expect(title).toHaveValue('自作を試す')
  await expect(room.getByLabel('持ち時間（秒）')).toHaveValue('30')
  expect(writes).toHaveLength(0)
  await button(page, '設定を保存').click()
  await expect(room).toBeHidden({ timeout: 25000 })
  expect(writes.map((w) => w.op)).toEqual(['rules.build', 'play.config'])
  await expect(doubtLabel(page)).toBeVisible()
  await saveTemplate(page, '下書きのダウト')
  await button(page, '設定を変更').click()
  await room.getByLabel('公式に切り替え').selectOption('standard')
  await button(page, '設定を保存').click()
  await expect(button(page, '試し対局')).toBeVisible()

  const guest = await browser.newPage()
  try {
    await guest.goto(page.url())
    await button(guest, '参加する').click()
    await guest.getByLabel('メッセージ', { exact: true }).fill('このまま遊ぼう')
    await button(guest, '送信').click()
    await expect(page.getByRole('log')).toContainText('このまま遊ぼう')
    await button(guest, '準備完了').click()
    await expect(button(page, '対局開始')).toBeEnabled()
    await button(page, '設定を変更').click()
    await button(page, '設定を保存').click()
    await expect(room).toBeHidden()
    await expect(button(page, '対局開始')).toBeEnabled()
    expect(writes).toHaveLength(3)
    await button(page, '設定を変更').click()
    await title.fill('参加中の卓')
    await button(page, '2分').click()
    await button(page, 'テンプレートを使う').click()
    await expect(page.getByRole('dialog')).toContainText('ほかの参加者がいるため')
    await page.getByRole('article', { name: '下書きのダウト' }).getByRole('button').first().click()
    await expect(button(page, 'すべて適用')).toHaveCount(0)
    await button(page, 'ルールだけ読み込む').click()
    await expect(title).toHaveValue('参加中の卓')
    await expect(room.getByLabel('持ち時間（秒）')).toHaveValue('120')
    await expect(room).toContainText('下書きのダウト')
    await button(page, '設定を保存').click()
    await expect(page.getByRole('heading', { name: '参加中の卓' })).toBeVisible()
    await expect(doubtLabel(guest)).toBeVisible()
    await expect(guest.getByRole('log')).toContainText('このまま遊ぼう')
    await expect(button(guest, '準備完了')).toBeVisible()
    expect(writes.at(-1)?.data.ruleTemplate).toBeTruthy()
  } finally {
    await guest.close()
  }
})

test('a complete template restores the saved room and bots only after confirmation', async ({
  page,
}) => {
  await openRoom(page)
  const room = settings(page)
  await room.getByLabel('部屋名').fill('練習の部屋')
  await room.getByLabel('定員').selectOption('3')
  await room.getByLabel('公開範囲').selectOption('private')
  await room.getByLabel('公式プリセット').selectOption('semiprime')
  await room.getByLabel('観戦者に手札を公開').check()
  await button(page, '30秒').click()
  await button(page, '設定を保存').click()
  await button(page, 'botを追加').click()
  await expect(page.getByText('初級bot 1', { exact: true })).toBeVisible()
  await saveTemplate(page, 'ひとり用')
  await openRoom(page)
  const current = page.url()
  await room.getByLabel('部屋名').fill('編集中')
  await button(page, 'テンプレートを使う').click()
  const preview = page.getByRole('article', { name: 'ひとり用' })
  await preview.getByRole('button').first().click()
  await expect(preview).toContainText('初級bot')
  await expect(preview).toContainText('観戦者に公開')
  await preview.getByRole('button', { name: 'ルールの詳細' }).click()
  await expect(page.getByRole('dialog', { name: 'ルールを確認' })).toContainText('半素数大富豪')
  await page.keyboard.press('Escape')
  await expect(preview).toBeVisible()
  page.once('dialog', (d) => d.dismiss())
  await button(page, 'すべて適用').click()
  await button(page, 'ルールだけ読み込む').click()
  await expect(room.getByLabel('公式プリセット')).toHaveValue('semiprime')
  await expect(room.getByLabel('部屋名')).toHaveValue('編集中')
  await expect(room.getByLabel('公開範囲')).toHaveValue('public')
  await button(page, 'テンプレートを使う').click()
  await page.getByRole('article', { name: 'ひとり用' }).getByRole('button').first().click()
  let warning = ''
  page.once('dialog', (d) => {
    warning = d.message()
    return d.accept()
  })
  await button(page, 'すべて適用').click()
  await expect(page.getByRole('dialog')).toBeHidden()
  expect(warning).toContain('編集中の内容は破棄')
  expect(warning).toContain('チャット履歴')
  await expect(page).toHaveURL(current)
  await expect(page.getByRole('heading', { name: '練習の部屋' })).toBeVisible()
  await expect(page.getByText('初級bot 1', { exact: true })).toBeVisible()
  await expect(page.getByText('1手30秒', { exact: true })).toBeVisible()
  await button(page, '設定を変更').click()
  await expect(room.getByLabel('公開範囲')).toHaveValue('private')
  await expect(room.getByLabel('定員')).toHaveValue('3')
  await expect(room.getByLabel('観戦者に手札を公開')).toBeChecked()
})

test('published revisions are searchable and the chosen revision is kept for clock edits', async ({
  page,
}) => {
  const changes: { buildId?: string; keepPreset?: boolean }[] = []
  page.on('websocket', (socket) =>
    socket.on('framesent', ({ payload }) => {
      const { op, data } = JSON.parse(String(payload))
      if (op === 'play.config') changes.push(data)
    }),
  )
  const name = '練習用プリセット' + Date.now()
  await page.goto('/#/rules/compose/doubt')
  await button(page, '保存').click()
  await page.getByLabel('作品名').fill(name)
  await button(page, '公開して保存').click()
  const link = page.getByRole('link', { name: 'この版の共有リンク' })
  await expect(link).toBeVisible({ timeout: 25000 })
  const first = (await link.getAttribute('href'))!.split('/').at(-1)
  await button(page, '保存').click()
  await page.getByRole('dialog').getByLabel('説明', { exact: true }).fill('新版です')
  await button(page, '新版を公開').click()
  await expect(page.getByRole('heading', { name: name + ' v2' })).toBeVisible({ timeout: 25000 })
  await openRoom(page)
  await button(page, '自作・公開から選ぶ').click()
  const picker = page.getByRole('dialog')
  await picker.getByRole('searchbox').fill(name)
  const item = picker.getByRole('article', { name })
  await expect(item).toContainText('新版です')
  await item.getByRole('combobox').selectOption({ label: 'v1' })
  await item.getByRole('button', { name: '使う' }).click()
  await expect(settings(page)).toContainText(name + ' v1')
  await button(page, '設定を保存').click()
  await expect(doubtLabel(page)).toBeVisible()
  await button(page, '設定を変更').click()
  await button(page, '30秒').click()
  await button(page, '設定を保存').click()
  await expect(page.getByText('1手30秒', { exact: true })).toBeVisible()
  await expect(doubtLabel(page)).toBeVisible()
  expect(changes[0].buildId).toBe(first)
  expect(changes[1].keepPreset).toBe(true)
})

test('the settings dialog preserves input and keyboard focus across pickers at 140%', async ({
  page,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({
        textSize: 140,
        cardSize: 140,
        theme: 'dark',
        highContrast: true,
        accent: '#2178b2',
      }),
    ),
  )
  await openRoom(page)
  const room = settings(page)
  await fits(page)
  const axe = await new AxeBuilder({ page }).include('dialog[open]').analyze()
  expect(axe.violations.map((v) => v.id)).toEqual([])
  const seconds = room.getByLabel('持ち時間（秒）')
  await seconds.fill('42')
  for (const name of ['ルールを調整', '自作・公開から選ぶ', 'テンプレートを使う']) {
    await button(page, name).press('Enter')
    await expect(room).toBeHidden()
    await fits(page)
    await page.keyboard.press('Escape')
    await expect(room).toBeVisible()
    await expect(button(page, name)).toBeFocused()
    await expect(seconds).toHaveValue('42')
  }
  await seconds.fill('0')
  await button(page, 'ルールを調整').click()
  await button(page, '設定を保存').click()
  await expect(room.getByRole('alert')).toContainText('持ち時間')
  await expect(seconds).toBeFocused()
})

test('joining during template selection blocks replacement and preserves the edited fields', async ({
  page,
  browser,
}) => {
  await openRoom(page)
  await button(page, '設定を保存').click()
  for (const name of ['公開用', '友達と', 'A', 'B', '短時間']) {
    await saveTemplate(page, name)
  }
  await button(page, '設定を変更').click()
  await settings(page).getByLabel('部屋名').fill('参加者を待っています')
  await button(page, 'テンプレートを使う').click()
  const picker = page.getByRole('dialog', { name: '部屋テンプレート' })
  await picker.getByRole('searchbox').fill('該当なし')
  await expect(picker.getByRole('status')).toContainText('一致するテンプレートがありません')
  await picker.getByRole('searchbox').fill('短時間')
  await picker.getByRole('article', { name: '短時間' }).getByRole('button').first().click()
  await expect(button(page, 'すべて適用')).toBeEnabled()
  const guest = await browser.newPage()
  try {
    await guest.goto(page.url())
    await button(guest, '参加する').click()
    await expect(picker.getByRole('alert')).toContainText('席順が変わりました')
    await expect(button(page, 'すべて適用')).toHaveCount(0)
    await expect(button(page, 'ルールだけ読み込む')).toBeDisabled()
    await button(page, '入力を残して席を更新').click()
    await expect(settings(page).getByLabel('部屋名')).toHaveValue('参加者を待っています')
    await expect(settings(page).getByLabel('先手').locator('option')).toHaveCount(3)
    await button(page, '設定を保存').click()
    await expect(guest.getByRole('heading', { name: '参加者を待っています' })).toBeVisible()
  } finally {
    await guest.close()
  }
})
