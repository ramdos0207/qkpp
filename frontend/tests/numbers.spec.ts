import { test, expect, type Page } from '@playwright/test'

function button(page: Page, name: string) {
  return page.locator('main').getByRole('button', { name, exact: true })
}
async function select(page: Page, rank: string) {
  await page
    .locator('main button[aria-pressed="false"]')
    .filter({ has: page.locator('[role="img"][aria-label="' + rank + '"]') })
    .first()
    .click()
}
async function mobileSize(page: Page) {
  expect(
    await page.locator('html').evaluate((el) => el.scrollWidth - el.clientWidth),
  ).toBeLessThanOrEqual(1)
}

test('number lookup works locally, on the server, with wildcards and card decompositions', async ({
  page,
}) => {
  await page.goto('/#/math/lookup/QK')
  await expect(page.getByRole('heading', { name: '素数', exact: true })).toBeVisible()
  await expect(page.getByText('No.198', { exact: true })).toBeVisible()
  await expect(page.getByText('4通り', { exact: true })).toBeVisible()
  await page.getByLabel('計算する場所').selectOption({ label: 'サーバーで計算' })
  const input = page.locator('main form input[type="text"]')
  await input.fill('1729')
  await button(page, '判定する').click()
  await expect(page.getByRole('heading', { name: '合成数', exact: true })).toBeVisible()
  await expect(button(page, '19')).toBeVisible()
  await input.fill('QX')
  await button(page, '判定する').click()
  await expect(page.getByRole('heading', { name: /素数になる宣言/ })).toBeVisible()
  await expect(page.locator('tbody').first().getByText('1213', { exact: true })).toBeVisible()
  await page.getByLabel('調べ方').selectOption('check')
  await input.fill('Q=2^2*3')
  await button(page, '検算する').click()
  await expect(page.getByText('正しい合成数出しです')).toBeVisible()
  await page.getByLabel('調べ方').selectOption('hand')
  await input.fill('Q223')
  await page.getByLabel('場に出す枚数').selectOption('1')
  await button(page, '探す').click()
  await expect(page.getByRole('cell', { name: 'Q = 2² × 3' })).toBeVisible()
})

test('live judging and score entry at 360px', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/math/live')
  await button(page, '記録係').click()
  await page.getByLabel('宣言された数または式').fill('QK')
  await button(page, '判定する').click()
  await expect(page.getByRole('heading', { name: '素数', exact: true })).toBeVisible()
  await button(page, '記録する').click()
  await expect(page.locator('main pre')).toContainText('先手:QK')
  await button(page, 'パスを記録').click()
  await expect(page.locator('main pre')).toContainText('後手:%')
  await mobileSize(page)
  await button(page, '記録を確認').click()
  await button(page, '内容を確認').click()
  await expect(page.locator('main table').getByText('1手', { exact: true })).toBeVisible()
})

test('play a lesson, solve the alternate factorization and inspect the solution', async ({
  page,
}) => {
  await page.goto('/#/learn/tutorial')
  await select(page, '7')
  await button(page, '出す').click()
  await expect(page.getByText('正解です。')).toBeVisible()
  await button(page, '次へ').click()
  await select(page, '9')
  await select(page, '7')
  await button(page, '出す').click()
  await expect(page.getByText('正解です。')).toBeVisible()
  await page.goto('/#/learn/puzzles/times')
  await select(page, '6')
  await button(page, '合成数出し ＝').click()
  await select(page, '2')
  await button(page, '×').click()
  await select(page, '3')
  await button(page, '出す').click()
  await expect(page.getByText('正解です。')).toBeVisible()
  await expect(page.getByText('作者の想定手順')).toBeVisible()
  await expect(page.getByText('見つかった勝ち初手')).toBeVisible()
})

test('daily deal is playable and identical in isolated sessions', async ({ browser, page }) => {
  const other = await browser.newPage()
  try {
    await page.goto('/#/learn/daily')
    await other.goto('/#/learn/daily')
    for (const p of [page, other]) {
      await button(p, '開始').click()
      await expect(p.locator('main button[aria-pressed]')).toHaveCount(11)
    }
    const cards = (p: Page) =>
      p
        .locator('main button[aria-pressed] [role="img"]')
        .evaluateAll((items) => items.map((e) => e.getAttribute('aria-label')))
    expect(await cards(page)).toEqual(await cards(other))
    await button(page, '引く ＋3秒').click()
    await expect(page.locator('main button[aria-pressed]')).toHaveCount(12)
  } finally {
    await other.close()
  }
})

test('verifies the editor, solves as a human and saves unverified drafts', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/learn/editor')
  await button(page, '必勝手順を検証').click()
  await expect(page.getByText('必勝手順を確認しました。')).toBeVisible()
  await page.getByLabel('自分の手札（第1席）').fill('4')
  await button(page, '必勝手順を検証').click()
  await expect(page.getByText(/必勝手順はありません/)).toBeVisible()
  await expect(page.getByText('この端末の下書き（1件）')).toBeVisible()
  await mobileSize(page)
  await page.goto('/#/learn/puzzles/cut')
  await select(page, '5')
  await select(page, '7')
  await button(page, '出す').click()
  await expect(page.getByText('場流し', { exact: true })).toBeVisible()
  await select(page, '3')
  await button(page, '出す').click()
  await expect(page.getByText('正解です。', { exact: true })).toBeVisible()
  await mobileSize(page)
})

test('reviews a memory card and runs an interactive 1001 check', async ({ page }) => {
  await page.goto('/#/learn/drill')
  await button(page, '素数').click()
  await button(page, '次の問題').click()
  await button(page, 'ヒントを見る').click()
  await expect(page.getByText(/各桁の和は/)).toBeVisible()
  await page.goto('/#/learn/tutorial')
  await button(page, '判定のコツ').click()
  await expect(page.getByText(/7で割り切れるので合成数/)).toBeVisible()
  await button(page, '答えを確認').click()
  await expect(page.getByText('合成数', { exact: true })).toBeVisible()
})
