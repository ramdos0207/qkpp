import { test, expect, type Page } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import type { Frame } from '../src/numbers/board'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })

async function declare(page: Page, value: string, finish = false) {
  await page.getByLabel('宣言された数または式').fill(value)
  await button(page, '判定する').click()
  if (finish) await page.getByLabel('上がり', { exact: true }).check()
  await button(page, '記録する').click()
}

test('venue clocks skip finished seats, distinguish 57 from its expression and allow undo', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 780 })
  await page.goto('/#/math/live')
  await button(page, '審判+記録').click()
  await button(page, '席を追加').click()
  await button(page, '対局を始める').click()
  await button(page, '時計を開始').click()
  await declare(page, '57')
  await expect(page.getByText('先手 の手番')).toBeVisible()
  const field = page.getByLabel('標準ルールでの場')
  await expect(field).toContainText('57で場が流れました。')
  await declare(page, '57=3*19')
  await expect(page.getByText('後手 の手番')).toBeVisible()
  await expect(field).toContainText('場　57（2枚）')
  await declare(page, 'QK', true)
  await expect(page.getByText('第3席 の手番')).toBeVisible()
  await button(page, 'パスを記録').click()
  await expect(page.getByText('先手 の手番')).toBeVisible()
  await button(page, 'パスを記録').click()
  await expect(page.getByText('第3席 の手番')).toBeVisible()
  await declare(page, 'X', true)
  await expect(page.getByRole('heading', { name: '終局' })).toBeVisible()
  await expect(page.locator('.clock .seat strong')).toHaveText(['3位', '1位', '2位'])
  await expect(button(page, '時計を開始')).toBeDisabled()
  await expect(page.locator('main pre')).toContainText('後手:QK#')
  await page.reload()
  await expect(page.locator('.clock .seat strong')).toHaveText(['3位', '1位', '2位'])
  await button(page, '1手戻す').click()
  await expect(page.getByText('第3席 の手番')).toBeVisible()
  await expect(button(page, '時計を開始')).toBeEnabled()
  await expect(page.locator('main pre')).not.toContainText('第3席:X#')
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360)
})

test('venue reload pauses the clock at the elapsed time and a pass can be undone', async ({
  page,
}) => {
  await page.clock.install()
  await page.goto('/#/math/live')
  await button(page, '審判+記録').click()
  await button(page, '対局を始める').click()
  const first = page.locator('.clock .seat strong').first()
  await button(page, '時計を開始').click()
  await page.clock.fastForward(12300)
  await expect(first).toHaveText(/0:4[678]/)
  await page.reload()
  await expect(button(page, '時計を開始')).toBeVisible()
  await expect(first).toHaveText(/0:4[678]/)
  await button(page, '時計を開始').click()
  await page.clock.fastForward(5100)
  await button(page, 'パスを記録').click()
  await expect(page.getByText('後手 の手番')).toBeVisible()
  await button(page, '1手戻す').click()
  await expect(first).toHaveText(/0:4[0123]/)
  await expect(button(page, '時計を開始')).toBeVisible()
})

test('a score sheet stays downloadable when device storage is full', async ({ page }) => {
  await page.addInitScript(() => {
    const original = Storage.prototype.setItem
    Storage.prototype.setItem = function (key, value) {
      if (key.startsWith('qk.v1.live.')) throw new DOMException('Full', 'QuotaExceededError')
      original.call(this, key, value)
    }
  })
  await page.goto('/#/math/live')
  await button(page, '審判+記録').click()
  await button(page, '対局を始める').click()
  await declare(page, 'QK')
  await expect(page.locator('main [role=alert]')).toContainText('端末に記録を保存できません')
  await expect(page.locator('main pre')).toHaveText('先手:QK')
  const pending = page.waitForEvent('download')
  await button(page, '数譜を保存').click()
  const file = await pending
  expect(file.suggestedFilename()).toMatch(/\.txt$/)
  expect(await readFile(await file.path(), 'utf8')).toBe('先手:QK\n')
})

test('automatic clock switch keeps the pending declaration and only adds time once', async ({
  page,
}) => {
  await page.goto('/#/math/live')
  await expect(page.getByLabel('宣言された数または式')).toHaveCount(0)
  await expect(button(page, '審判')).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByLabel('判定するたびに時計を切り替える')).toBeChecked()
  await expect(page.getByLabel('第1席の名前')).toBeVisible()
  await expect(page.getByLabel('修正する席')).toBeHidden()
  await expect(page.getByLabel('共有する情報')).toBeHidden()
  const correction = page.getByText('残り時間の修正・リセット')
  await correction.press('Enter')
  await expect(page.getByLabel('修正する席')).toBeVisible()
  const seconds = page.getByLabel('残り時間（秒）')
  await button(page, '+5秒').click()
  await expect(seconds).toHaveValue('65')
  await button(page, '時計をリセット').click()
  await expect(seconds).toHaveValue('60')
  await correction.press('Enter')
  await button(page, '審判+記録').click()
  await button(page, '3分＋2秒').click()
  await button(page, '対局を始める').click()
  await expect(page.getByLabel('引いた札')).toHaveCount(0)
  await expect(page.getByLabel('修正する席')).toBeVisible()
  await expect(page.getByLabel('第1席の名前')).toBeVisible()
  const clocks = page.locator('.clock .seat strong')
  const active = page.locator('.clock .active')
  await page.getByLabel('宣言された数または式').fill('QK')
  await button(page, '判定する').click()
  await expect(active).toContainText('後手')
  await expect(clocks).toHaveText(['3:02', '3:00'])
  await page.reload()
  await button(page, '宣言を直す').click()
  await expect(active).toContainText('先手')
  await expect(clocks).toHaveText(['3:00', '3:00'])
  await declare(page, '23')
  await expect(active).toContainText('後手')
  await expect(clocks).toHaveText(['3:02', '3:00'])
  await expect(page.locator('main pre')).toHaveText('先手:23')
  await button(page, '1手戻す').click()
  await expect(clocks).toHaveText(['3:00', '3:00'])
  await button(page, '判定を取り消す').click()
  await button(page, '設定に戻る').click()
  await page.getByLabel('判定するたびに時計を切り替える').uncheck()
  await page.reload()
  await expect(page.getByLabel('判定するたびに時計を切り替える')).not.toBeChecked()
  await button(page, '対局を始める').click()
  await page.getByLabel('宣言された数または式').fill('QK')
  await button(page, '判定する').click()
  await expect(button(page, '記録する')).toBeEnabled()
  await expect(active).toContainText('先手')
  await button(page, '記録する').click()
  await expect(active).toContainText('後手')
})

test('full sheets recover initial hands using draws, penalties and the final hand', async ({
  page,
}) => {
  await page.goto('/#/math/live')
  await button(page, '審判+記録').click()
  await page.getByLabel('フル数譜モード').check()
  await button(page, '対局を始める').click()
  await expect(page.getByRole('alert')).toContainText('第1席の初期手札')
  await page
    .getByRole('combobox', { name: '初期手札' })
    .selectOption({ label: '終局後に数譜から補完' })
  await expect(page.locator('main')).not.toContainText(
    /開始時には記録しません|上がった席は自動で逆算|引いた札を記録します|リンクを作ると共有/,
  )
  await button(page, '対局を始める').click()
  await page.getByLabel('宣言された数または式').fill('4')
  await button(page, '判定する').click()
  await page.getByLabel('ペナルティの札').fill('J')
  await button(page, '記録する').click()
  await page.getByLabel('引いた札').fill('K')
  await declare(page, 'QK', true)
  const sheet = page.locator('main pre')
  await expect(sheet).toContainText('後手:(Q)')
  await page.getByLabel('先手の残った札').fill('4')
  await expect(page.getByRole('alert')).toContainText('引いたJ')
  await expect(sheet).toContainText('後手:(Q)')
  await page.getByLabel('先手の残った札').fill('4J')
  await expect(sheet).toHaveText('先手:(4)\n後手:(Q)\n先手:4,P(J)\n後手:D(K)QK#')
  await page.reload()
  await expect(page.locator('main pre')).toHaveText('先手:(4)\n後手:(Q)\n先手:4,P(J)\n後手:D(K)QK#')
})

for (const audience of ['players', 'spectators', 'analysis']) {
  test('mirror scope ' + audience + ' sends only permitted fields', async ({ page, browser }) => {
    const mirror = await browser.newPage()
    const frames: Frame[] = []
    page.on('websocket', (socket) =>
      socket.on('framesent', ({ payload }) => {
        const packet = JSON.parse(String(payload))
        if (packet.op === 'math.cast' && packet.data.frame) frames.push(packet.data.frame)
      }),
    )
    try {
      await page.goto('/#/math/live')
      await button(page, '審判+記録').click()
      await page.getByLabel('フル数譜モード').check()
      await page.getByLabel('先手の初期手札').fill('QK57')
      await page.getByLabel('後手の初期手札').fill('A739')
      const sharing = page.locator('summary').filter({ hasText: 'ミラーリング画面' })
      await sharing.press('Enter')
      await page.getByLabel('共有する情報').selectOption(audience)
      await sharing.press('Enter')
      if (audience === 'analysis') {
        await expect(page.getByText(/候補手から手札が分かる/)).toBeVisible()
      }
      await page.getByLabel('この端末に表示する情報').selectOption({ label: '判定結果だけ' })
      await button(page, '対局を始める').click()
      await expect(page.getByRole('heading', { name: '画面をミラーリング' })).toBeVisible()
      await button(page, 'リンクを作る').click()
      const link = page.locator('main a[href*="/math/mirror/"]')
      await mirror.goto((await link.getAttribute('href'))!)
      if (audience === 'analysis') {
        await expect(mirror.getByText('推定勝率', { exact: true })).toBeVisible()
        await expect(mirror.getByText('1席の候補手')).toBeVisible()
        await expect(mirror.locator('main')).toContainText('%')
      }
      await page.getByLabel('引いた札').fill('T')
      await declare(page, '57')
      await expect(mirror.getByText('57', { exact: true })).toBeVisible()
      await expect(page.locator('main')).not.toContainText('グロタンカット')
      await expect.poll(() => frames.at(-1)?.reading.number).toBe('57')
      await expect.poll(() => frames.at(-1)?.score?.value).toBe('')
      if (audience === 'players') {
        await expect(mirror.locator('main')).not.toContainText(/グロタンカット|直近の手/)
        expect(frames.every((f) => !f.reading.detail && !f.recent)).toBeTruthy()
      } else {
        await expect(mirror.locator('main')).toContainText('グロタンカット')
        await expect(mirror.locator('main')).toContainText('1席　57')
      }
      if (audience === 'analysis') {
        await expect.poll(() => frames.at(-1)?.analysis?.moves.length).toBeGreaterThan(0)
        await declare(page, 'QK')
        await expect(mirror.getByText('2席の候補手')).toBeVisible()
        await declare(page, '23')
        await expect(mirror.getByText(/分析できません/)).toBeVisible()
        await expect(mirror.getByText('推定勝率', { exact: true })).toHaveCount(0)
      } else {
        expect(frames.every((f) => !f.analysis)).toBeTruthy()
      }
      expect(frames.length).toBeGreaterThan(0)
      for (const f of frames) {
        expect(f.audience).toBe(audience)
        // A legitimate all-out candidate can match the initial hand verbatim.
        if (f.analysis) expect(Object.keys(f.analysis).sort()).toEqual(['moves', 'rates'])
        expect(JSON.stringify({ ...f, analysis: undefined })).not.toMatch(
          /先手|後手|D\(T\)|QK57|A739|P\(/,
        )
      }
      await button(page, '共有を停止').click()
      await button(page, '設定に戻る').click()
      await expect(page.getByLabel('先手の初期手札')).toHaveValue('QK57')
      await page.getByLabel('この端末に表示する情報').selectOption({ label: '詳細も表示' })
      await button(page, '対局に戻る').click()
      await expect(page.locator('main pre')).toHaveText(
        /^先手:\(QK57\)\n後手:\(A739\)\n先手:D\(T\)57/,
      )
    } finally {
      await mirror.close()
    }
  })
}
