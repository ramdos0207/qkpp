import { requireFeatures } from './features'
import { test, expect } from '@playwright/test'
import {
  defaults,
  ink,
  luminance,
  normalize,
  quietNow,
  readable,
  validShortcut,
} from '../src/preferences'

test('quiet hours cover midnight, hours on one day, and all day', () => {
  const at = (hour: number, minute = 0) => new Date(2026, 11, 23, hour, minute)
  const quiet = { ...defaults, quiet: true }
  expect(quietNow(defaults, at(23))).toBeFalsy()
  expect(quietNow(quiet, at(21, 59))).toBeFalsy()
  expect(quietNow(quiet, at(22))).toBeTruthy()
  expect(quietNow(quiet, at(0))).toBeTruthy()
  expect(quietNow(quiet, at(6, 59))).toBeTruthy()
  expect(quietNow(quiet, at(7))).toBeFalsy()
  const afternoon = { ...quiet, quietStart: '12:00', quietEnd: '13:30' }
  expect(quietNow(afternoon, at(13, 29))).toBeTruthy()
  expect(quietNow(afternoon, at(13, 30))).toBeFalsy()
  expect(quietNow({ ...quiet, quietStart: quiet.quietEnd }, at(9))).toBeTruthy()
})
test('custom colors maintain a readable contrast ratio', () => {
  function contrast(a: string, b: string) {
    const fg = luminance(a),
      bg = luminance(b)
    return (Math.max(fg, bg) + 0.05) / (Math.min(fg, bg) + 0.05)
  }
  for (let i = 0; i < 256; i++) {
    const color = '#' + i.toString(16).padStart(2, '0').repeat(3)
    expect(contrast(color, ink(color))).toBeGreaterThanOrEqual(4.5)
    for (const background of ['#202823', '#f5f7f6']) {
      expect(contrast(readable(color, background), background)).toBeGreaterThanOrEqual(4.5)
    }
  }
})
test('key and settings imports cannot consume card-entry keys', () => {
  expect(validShortcut('q')).toBeFalsy()
  expect(validShortcut('K')).toBeFalsy()
  expect(validShortcut('Enter')).toBeTruthy()
  expect(normalize({ playKey: 'J', quietStart: '25:00', accent: '', countdown: -10 })).toEqual(
    defaults,
  )
})
test('settings preview only the cards and home order on the relevant tabs', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/settings')
  const example = page.getByRole('heading', { name: '表示例' })
  for (const name of [
    '表示',
    'アクセシビリティ',
    '操作',
    '音',
    '通知',
    '書き出し・読み込み',
    'ホーム',
  ]) {
    await page.getByRole('button', { name, exact: true }).press('Enter')
    await expect(example).toHaveCount(['表示', 'アクセシビリティ'].includes(name) ? 1 : 0)
    await expect(page.getByRole('heading', { name: 'ホームでの順番' })).toHaveCount(
      name === 'ホーム' ? 1 : 0,
    )
  }
})

test('the highlight color only fills the turn dot and resets independently', async ({ page }) => {
  await page.goto('/#/settings/display')
  const base = page.getByLabel('基本色', { exact: true })
  const highlight = page.getByLabel('強調色', { exact: true })
  const turn = page.getByText('あなたの手番', { exact: true })
  const dotColor = () => turn.evaluate((el) => getComputedStyle(el, '::before').backgroundColor)
  await expect(base).toHaveValue('#047d2a')
  await expect(highlight).toHaveValue('#ff7f27')
  await expect(turn).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)')
  await expect.poll(dotColor).toBe('rgb(255, 127, 39)')
  await page.getByRole('button', { name: '#0c5696を選択' }).press('Enter')
  await highlight.fill('#a65c25')
  await expect.poll(dotColor).toBe('rgb(166, 92, 37)')
  await page.getByRole('button', { name: '設定を保存' }).click()
  await page.reload()
  await expect(highlight).toHaveValue('#a65c25')
  await page.getByRole('button', { name: '強調色を戻す' }).press('Enter')
  await expect(highlight).toHaveValue('#ff7f27')
  await expect.poll(dotColor).toBe('rgb(255, 127, 39)')
  await expect(base).toHaveValue('#0c5696')
})
test('analysis uses a deep green table and readable text on a light revolution label', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.addInitScript(() =>
    localStorage.setItem('qk.v1.prefs', JSON.stringify({ theme: 'dark', tertiary: '#ffeeaa' })),
  )
  await page.goto('/#/learn/editor')
  await page.getByRole('checkbox', { name: '革命中', exact: true }).check()
  await page.getByRole('button', { name: 'ここから手を試す' }).click()
  const field = page.locator('.felt')
  const label = field.getByText('革命中', { exact: true })
  await expect(field).toHaveCSS('background-color', 'rgb(14, 71, 33)')
  await expect(label).toHaveCSS('background-color', 'rgb(255, 238, 170)')
  await expect(label).toHaveCSS('color', 'rgb(0, 0, 0)')
})
test('guest settings only read and write their own storage version', async ({ page }) => {
  await page.addInitScript(() => {
    for (const key of ['qk.prefs', 'qk.v2.prefs']) {
      localStorage.setItem(key, JSON.stringify({ quietStart: '23:45' }))
    }
  })
  await page.goto('/#/settings')
  await page.getByRole('button', { name: '通知', exact: true }).click()
  await page.getByRole('checkbox', { name: /音・振動を休止/ }).check()
  await expect(page.getByLabel('開始', { exact: true })).toHaveValue(defaults.quietStart)
  await page.getByRole('button', { name: '設定を保存' }).click()
  expect(
    await page.evaluate(() =>
      ['qk.prefs', 'qk.v1.prefs', 'qk.v2.prefs'].map(
        (key) => JSON.parse(localStorage.getItem(key)!).quietStart,
      ),
    ),
  ).toEqual(['23:45', defaults.quietStart, '23:45'])
})

test('guest settings preview, file round trip and 360px at enlarged size', async ({ page }) => {
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/settings')
  await button('アクセシビリティ').click()
  await page.getByRole('slider', { name: /文字の大きさ/ }).press('End')
  await page.getByRole('checkbox', { name: /コントラスト/ }).check()
  await expect(page.locator('html')).toHaveAttribute('data-contrast', 'high')
  await button('通知').click()
  await page.getByRole('checkbox', { name: /音・振動を休止/ }).check()
  await page.getByLabel('開始', { exact: true }).fill('23:00')
  for (const tab of ['通知', '操作', '表示', '音', 'アクセシビリティ', '書き出し・読み込み']) {
    await button(tab).click()
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
      tab,
    ).toBeLessThanOrEqual(360)
  }
  const pending = page.waitForEvent('download')
  await button('ファイルに書き出す').click()
  const download = await pending
  const chunks = []
  for await (const chunk of await download.createReadStream()) chunks.push(chunk)
  const content = Buffer.concat(chunks)
  expect(JSON.parse(content.toString()).settings.quietStart).toBe('23:00')
  expect(content.toString()).not.toContain('password')
  await button('取り消す').click()
  const file = page.locator('input[type="file"]')
  await file.setInputFiles({
    name: 'test.json',
    mimeType: 'application/json',
    buffer: Buffer.from('{}'),
  })
  await expect(page.getByRole('alert').filter({ hasText: /読み込めませんでした/ })).toBeVisible()
  await file.setInputFiles({
    name: 'qkpp-settings.json',
    mimeType: 'application/json',
    buffer: content,
  })
  await button('設定を保存').click()
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-contrast', 'high')
  await button('通知').click()
  await expect(page.getByLabel('開始', { exact: true })).toHaveValue('23:00')
})

test('a blocked guest store does not claim settings were saved', async ({ page }) => {
  await page.addInitScript(() => {
    const original = Storage.prototype.setItem
    Storage.prototype.setItem = function (key, value) {
      if (key === 'qk.v1.prefs') throw new DOMException('Quota', 'QuotaExceededError')
      original.call(this, key, value)
    }
  })
  await page.goto('/#/settings/display')
  await page.getByRole('combobox', { name: 'テーマ', exact: true }).selectOption('dark')
  const save = page.getByRole('button', { name: '設定を保存', exact: true })
  await save.click()
  await expect(page.locator('main')).toContainText('設定を保存できませんでした。')
  await expect(save).toBeEnabled()
  await expect(page.locator('main')).toContainText('未保存')
})
