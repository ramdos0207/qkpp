import { requireFeatures } from './features'
import { defaults } from '../src/numbers/position'
import { importSetup, portable } from '../src/numbers/position-share'
import { finish } from '../src/plans/finish'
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

test('the lookup keypad switches between judging a number and checking a formula at 360px', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/math')
  const input = page.getByRole('textbox', { name: '数または式' })
  const output = page.locator('main .output')
  await expect(page.getByLabel('詳細を表示')).toBeChecked()
  await expect(page.getByLabel('リアルタイムモード')).toBeChecked()
  await expect(output).toBeEmpty()
  for (const key of ['=', '×', 'xⁿ（累乗）']) await expect(button(page, key)).toBeVisible()
  await expect(page.getByLabel('調べ方')).toHaveCount(0)
  await button(page, 'Q').click()
  await expect(output.getByRole('heading', { name: '合成数', exact: true })).toBeVisible()
  await button(page, '=').click()
  await expect(button(page, '検算する')).toBeVisible()
  await expect(output).toBeEmpty()
  await button(page, '1文字消す').click()
  await expect(button(page, '判定する')).toBeVisible()
  for (const key of ['=', '2', 'xⁿ（累乗）', '2', '×', '3']) await button(page, key).click()
  await expect(input).toHaveValue('Q=2^2*3')
  await expect(output).toContainText('正しい合成数出しです')
  const history = page.getByRole('region', { name: '履歴', exact: true })
  await expect(history).toHaveCount(0)
  expect(await page.evaluate(() => window.scrollY)).toBe(0)
  await button(page, '検算する').click()
  await expect(history.getByRole('row')).toHaveCount(1)
  await expect(button(page, '履歴を消す')).toBeVisible()
  await button(page, 'クリア').click()
  await expect(output).toBeEmpty()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(button(page, '判定する')).toBeVisible()
  await input.fill('QK')
  await input.press('Enter')
  await expect(page.getByRole('heading', { name: '素数', exact: true })).toBeVisible()
  await expect(history.getByRole('row')).toHaveCount(2)
  await input.fill('57')
  await input.press('Enter')
  await expect(history.getByRole('row')).toHaveCount(3)
  await history.getByRole('button', { name: 'Q = 2² × 3' }).press('Enter')
  await expect(page.getByText('正しい合成数出しです')).toBeVisible()
  await mobileSize(page)
  await button(page, '履歴を消す').click()
  await history.getByRole('button', { name: '削除' }).click()
  await expect(history).toHaveCount(0)
})

test('realtime lookup waits for complete inputs and respects manual mode', async ({ page }) => {
  await page.clock.install()
  await page.goto('/#/math/check')
  const input = page.getByLabel('数または式')
  const realtime = page.getByLabel('リアルタイムモード')
  const output = page.locator('main .output')
  await expect(output).toBeEmpty()
  for (const partial of ['6=', '6=2×', '6=2^']) {
    await input.fill(partial)
    await page.clock.fastForward(500)
    await expect(output).toBeEmpty()
    await expect(page.getByRole('alert')).toHaveCount(0)
  }
  await input.fill('６＝２×３')
  await expect(output).toContainText('右辺の積　6')
  await input.fill('QK')
  await expect(output).toContainText('No.198')
  await expect(input).toBeFocused()
  await realtime.uncheck()
  await page.reload()
  await expect(realtime).not.toBeChecked()
  await input.fill('57')
  await page.clock.fastForward(500)
  await expect(output).toBeEmpty()
  await input.press('Enter')
  await expect(output).toContainText('合成数')
  await input.fill('QX')
  await expect(output).toBeEmpty()
  await realtime.check()
  await expect(output).toContainText('素数になる宣言')
  await expect(page.getByText('履歴', { exact: true })).toBeVisible()
  await expect(page.getByRole('region', { name: '履歴' }).getByRole('row')).toHaveCount(1)
})

// Hold selected Wasm requests, leaving other operations and their real
// results undisturbed. Tests can release them in a deterministic order.
async function pauseCalculations(page: Page, tasks: Record<string, string[]>) {
  await page.addInitScript((tasks) => {
    const BrowserWorker = window.Worker
    window.Worker = class extends BrowserWorker {
      postMessage(message: { request: { input: string; op: string } }) {
        const { op, input } = message.request
        if (tasks[input]?.includes(op)) {
          Object.assign(window, { ['resume_' + op]: () => super.postMessage(message) })
        } else super.postMessage(message)
      }
    }
  }, tasks)
}

test('realtime lookup keeps the previous result and shows each completed calculation', async ({
  page,
}) => {
  await pauseCalculations(page, { '57': ['info', 'factors'] })
  await page.goto('/#/math')
  const input = page.getByLabel('数または式')
  const output = page.locator('main .output')
  await input.fill('QK')
  await expect(output).toContainText('No.198')
  await expect(output.locator('.permutation')).toContainText('1213')
  await input.fill('57')
  await expect(output.locator('.large')).toHaveText('1213')
  await expect(output.getByText('計算中…', { exact: true })).toBeVisible()
  await expect(output).toContainText('No.198')
  await page.evaluate(() => (window as any).resume_info())
  await expect(output.locator('.large')).toHaveText('57')
  await expect(output).toContainText('3の倍数です')
  await expect(output).toContainText('グロタンカット')
  await expect(output).toContainText('素因数分解を計算中')
  await expect(output).not.toContainText('計算上限')
  await expect(output.locator('.factorization')).toHaveCount(0)
  await page.evaluate(() => (window as any).resume_factors())
  await expect(output.locator('.factorization button')).toHaveText(['3', '19'])
  await expect(output).not.toContainText('計算中')
  await expect(page.getByRole('region', { name: '履歴' })).toHaveCount(0)
  await expect(input).toBeFocused()
})

test('a pending search keeps the previous list labelled and never mixes input values', async ({
  page,
}) => {
  await pauseCalculations(page, { '1729': ['permutation'], '6=2*3': ['check'] })
  await page.goto('/#/math')
  const input = page.getByLabel('数または式')
  const output = page.locator('main .output')
  const list = output.locator('.permutation')
  await input.fill('QK')
  await expect(list).toContainText('1213')
  await input.fill('1729')
  await expect(output.locator('.factorization button')).toHaveText(['7', '13', '19'])
  await expect(list).toContainText('並べ替えを計算中')
  await expect(list).toContainText('前の入力　QK')
  await expect(list).toContainText('1213')
  await input.fill('Q=2^2*3')
  await expect(output).toContainText('右辺の積　12')
  await expect(list).toHaveCount(0)
  await input.fill('6=2*3')
  await expect(output).toContainText('計算中')
  await expect(output.locator('.expression')).toContainText('12')
  await expect(output).toContainText('右辺の積　12')
  await input.clear()
  await expect(output).toBeEmpty()
})

test('a slow permutation count leaves the known primes visible and never reports a partial total', async ({
  page,
}) => {
  await pauseCalculations(page, { '1779K': ['permutationCount'] })
  await page.goto('/#/math/lookup/1779K')
  const results = page.locator('main .permutation')
  await expect(results.getByRole('status')).toHaveText('通り数を計算中…')
  await expect(results.locator('button, strong')).toHaveCount(10)
  await expect(results.getByRole('status')).toHaveCount(0)
  await expect(results.locator('p')).toHaveText('ほか')
  await expect(results).not.toContainText('通り')
  await page.getByLabel('数または式').fill('QK')
  await expect(results).toContainText('全1通り')
})

test('a delayed local preview cannot replace a newer result', async ({ page }) => {
  await page.addInitScript(() => {
    const BrowserWorker = window.Worker
    window.Worker = class extends BrowserWorker {
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options)
        this.addEventListener('message', (event) => {
          if (event.data.data?.number !== '57') return
          event.stopImmediatePropagation()
          const id = event.data.id
          Object.assign(window, {
            releasePreview: () =>
              this.dispatchEvent(
                new MessageEvent('message', { data: { id, error: '以前の計算です。' } }),
              ),
          })
        })
      }
    }
  })
  await page.goto('/#/math')
  const input = page.getByLabel('数または式')
  await input.fill('57')
  await page.waitForFunction(() => 'releasePreview' in window)
  await input.fill('QK')
  await expect(page.getByText('No.198')).toBeVisible()
  await page.evaluate(() => (window as any).releasePreview())
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(page.getByText('No.198')).toBeVisible()
})

test('number lookup and hands use only the local calculator', async ({ page }) => {
  const requests: string[] = []
  page.on('request', (req) => {
    if (new URL(req.url()).pathname === '/api/math') requests.push(req.url())
  })
  await page.goto('/#/math/lookup/QK')
  await expect(page.getByRole('heading', { name: '素数', exact: true })).toBeVisible()
  await expect(page.getByText('No.198', { exact: true })).toBeVisible()
  await expect(page.locator('main')).not.toContainText(
    /札での作り方|図鑑で見る|暗記リストに追加|前の素数|次の素数|入力した1文字|X は3枚/,
  )
  await expect(page.getByLabel('計算する場所')).toHaveCount(0)
  const input = page.locator('main form input[type="text"]')
  await input.fill('1729')
  await button(page, '判定する').click()
  await expect(page.getByRole('heading', { name: '合成数', exact: true })).toBeVisible()
  await expect(button(page, '19')).toBeVisible()
  await input.fill('QX')
  await button(page, '判定する').click()
  await expect(page.getByRole('heading', { name: /素数になる宣言/ })).toBeVisible()
  await expect(page.locator('tbody').first().getByText('1213', { exact: true })).toBeVisible()
  await input.fill('Ｑ＝２＾２×３')
  await button(page, '検算する').click()
  await expect(page.getByText('正しい合成数出しです')).toBeVisible()
  await page.locator('main').getByRole('link', { name: '手札から探す' }).click()
  await expect(button(page, '=')).toHaveCount(0)
  const hand = page.getByRole('textbox', { name: '手札' })
  await expect(hand).toHaveValue('')
  await expect(hand).toHaveJSProperty('placeholder', '')
  await expect(page.locator('main .output')).toBeEmpty()
  await hand.fill('Q223')
  await page.getByLabel('1手の上限枚数').selectOption('1')
  await button(page, '探す').click()
  await expect(page.getByRole('cell', { name: 'Q = 2² × 3' })).toBeVisible()
  await expect(page.getByText('履歴', { exact: true })).toBeVisible()
  await hand.fill('X')
  await hand.press('Enter')
  await expect(page.getByRole('heading', { name: /Xの1枚出し.*場流し/ })).toBeVisible()
  await expect(page.locator('main .output')).not.toContainText('ジョーカー1枚でも出せます')
  await expect(page.getByLabel('計算する場所')).toHaveCount(0)
  expect(requests).toEqual([])
})

test('plans follow the revolution, reject three solo jokers and mark unfinished searches', () => {
  const moves = [
    { text: 'A729', number: '1729', special: true, prime: false, values: [] },
    { text: 'QK', number: '1213', special: false, prime: true, values: [] },
    { text: 'AA', number: '11', special: false, prime: true, values: [] },
  ]
  const input = {
    cards: 'A729QKAA',
    hand: { moves, joker: false, partial: false },
    first: [0],
    soloX: false,
    reverse: false,
  }
  expect(finish(input).options[0].plays.map((p) => p.text)).toEqual(['A729', 'AA', 'QK'])
  expect(finish({ ...input, reverse: true }).options[0].plays.map((p) => p.text)).toEqual([
    'A729',
    'QK',
    'AA',
  ])
  expect(finish(input, 0)).toMatchObject({ partial: true, options: [] })
  expect(
    finish({
      ...input,
      cards: 'XXX',
      hand: { moves: [], joker: true, partial: false },
      first: [],
      soloX: true,
    }).options,
  ).toEqual([])
})

test('hand limits follow input, apply to every play and survive history', async ({ page }) => {
  await page.goto('/#/math/hand')
  const input = page.getByRole('textbox', { name: '手札' })
  const limit = page.getByLabel('1手の上限枚数')
  const plans = page.getByRole('region', { name: '組み切りの候補' })
  const best = plans.locator('.best strong.number')
  await expect(limit).toBeDisabled()
  await input.fill('４ ５７')
  await expect(limit).toHaveValue('3')
  await input.fill('457QK')
  await expect(limit).toHaveValue('5')
  await input.press('Enter')
  await expect(plans).toContainText('1手で上がり')
  await limit.selectOption('3')
  await expect(plans).toHaveCount(0)
  await button(page, '探す').click()
  await expect(best).toHaveText(['57', '4QK'])
  await expect(plans).not.toContainText('1手で上がり')
  await page.getByLabel('場の数').fill('73')
  await expect(best).toHaveText(['QK', '547'])
  await page.getByLabel('場の数').fill('')
  await input.fill('578QK')
  await input.press('Enter')
  await expect(best).toHaveText(['QK', '857'])
  await input.fill('8QK')
  await input.press('Enter')
  await expect(plans).toContainText('手札を使い切る組み方が見つかりません')
  const history = page.getByRole('region', { name: '履歴' })
  await history.getByRole('button', { name: '457QK' }).first().click()
  await expect(limit).toHaveValue('3')
  await expect(best).toHaveText(['57', '4QK'])
  await button(page, 'クリア').click()
  await expect(limit).toBeDisabled()
  await input.fill('2345557789J')
  await expect(limit).toHaveValue('11')
  await limit.selectOption('4')
  await input.press('Enter')
  await expect(best).toHaveText(['57', '4785 = 3 × 5 × J × 29'])
})

test('completed hands include cuts, duplicate cards, X and reversed leads', async ({ page }) => {
  await page.goto('/#/math/hand/AAQK')
  const limit = page.getByLabel('1手の上限枚数')
  const input = page.getByRole('textbox', { name: '手札' })
  const plans = page.getByRole('region', { name: '組み切りの候補' })
  const best = plans.locator('.best strong.number')
  await expect(limit).toHaveValue('4')
  await expect(best).toHaveText(['QK', 'AA'])
  await page.getByLabel('革命中').check()
  await expect(best).toHaveText(['AA', 'QK'])
  await input.fill('2357QK')
  await limit.selectOption('2')
  await input.press('Enter')
  await expect(best).toHaveText(['57', 'QK', '23'])
  await input.fill('XX')
  await limit.selectOption('1')
  await input.press('Enter')
  await expect(best).toHaveText(['X', 'X'])
  await input.fill('Q223')
  await input.press('Enter')
  await expect(plans.locator('.finish strong')).toHaveText('Q = 2² × 3')
  await input.fill('2222')
  await input.press('Enter')
  await expect(best).toHaveText(['2', '2', '2', '2'])
  await input.fill('22222222222222222222222222222222')
  await input.press('Enter')
  await expect(best).toHaveCount(32)
  await button(page, 'クリア').click()
  await input.fill('A23456789TJK')
  await expect(limit).toHaveValue('12')
  await input.press('Enter')
  await expect(plans).toContainText('探索の上限')
  await expect(plans.locator('.finish strong')).toHaveText(/^[A2-9TJK]{12}$/)
})

test('hand plans fit small screens with large text and keyboard input', async ({ page }) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({ theme: 'dark', textSize: 140, cardSize: 140 }),
    ),
  )
  await page.goto('/#/math/hand/2345557789J')
  await page.getByLabel('1手の上限枚数').selectOption('4')
  await button(page, '探す').press('Enter')
  await expect(page.locator('.best strong.number')).toHaveText(['57', '4785 = 3 × 5 × J × 29'])
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 880 })
    await mobileSize(page)
  }
})

test('Exponent towers are checked right to left on the device', async ({ page }) => {
  await page.goto('/#/math/check')
  const input = page.locator('main form input[type="text"]')
  await input.fill('256=2^2^3')
  await button(page, '検算する').click()
  await expect(page.getByText('正しい合成数出しです')).toBeVisible()
  await expect(page.locator('strong.expression sup sup')).toHaveText('3')
  await input.fill('64=2^2^3')
  await button(page, '検算する').click()
  await expect(page.getByText('式が正しくありません')).toBeVisible()
  await expect(page.getByText('右辺の積　256')).toBeVisible()
})

test('live judging and score entry at 360px', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/math/live')
  await button(page, '審判+記録').click()
  await button(page, '対局を始める').click()
  await page.getByLabel('宣言された数または式').fill('QK')
  await button(page, '判定する').click()
  await expect(page.getByRole('heading', { name: '素数', exact: true })).toBeVisible()
  await button(page, '記録する').click()
  await expect(page.locator('main pre')).toContainText('先手:QK')
  await button(page, 'パスを記録').click()
  await expect(page.locator('main pre')).toContainText('後手:%')
  await mobileSize(page)
  await button(page, '次の対局').press('Enter')
  await expect(page.locator('main')).not.toContainText(/承認|記録を確認|控え/)
  await button(page, '数譜を消して次の対局へ').click()
  await expect(button(page, '対局を始める')).toBeVisible()
  await expect(page.locator('main')).not.toContainText(/承認|ID（任意）/)
})

test('long book entries keep exact counts, quick navigation and the encounter tabs at 360px', async ({
  page,
}) => {
  requireFeatures('stats')
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/stats/book')
  const modal = page.getByRole('dialog')
  async function open(value: string) {
    await page.getByLabel('数で絞り込み').fill(value)
    await button(page, '数のページを開く').click()
    await expect(modal.getByRole('heading', { name: value, exact: true })).toBeVisible()
    await expect(modal.getByRole('button', { name: '自分の記録' })).toBeVisible()
  }
  const close = () => modal.getByRole('button', { name: '閉じる', exact: true }).click()
  const lookup = modal.getByRole('link', { name: '素数判定で詳しく調べる' })
  await open('57896044618658097711785492504343953926634992332820282019728792003956564819949')
  await expect(modal.getByText('素数（確率的判定）', { exact: true })).toBeVisible()
  await expect(modal.getByText(/ジョーカーを使わずに作れる並びはありません/)).toBeVisible()
  await expect(lookup).toHaveCount(0)
  await close()
  await open('1'.repeat(512))
  const total =
    '72639767602615659833415769076743441675530755653534070653184546540063470576806357692953027861477736726533858'
  await expect(modal.getByText('合成数', { exact: true })).toBeVisible()
  await expect(modal.getByText('札での作り方　' + total + '通り')).toBeVisible()
  await expect(modal.getByText('1通り目　256枚')).toBeVisible()
  await modal.getByRole('button', { name: '最後へ' }).click()
  await expect(modal.getByText(total + '通り目　512枚')).toBeVisible()
  await expect(modal.getByRole('button', { name: '次へ', exact: true })).toBeDisabled()
  await modal.getByRole('button', { name: '次の札' }).click()
  await expect(modal.getByText('25〜48枚目')).toBeVisible()
  await modal.getByLabel('並びの番号').fill('9007199254740993')
  await modal.getByRole('button', { name: '通り目へ' }).click()
  await expect(modal.getByText(/9007199254740993通り目/)).toBeVisible()
  await expect(lookup).toHaveCount(0)
  expect(await modal.evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(1)
  await close()
  await open('1213')
  await expect(modal.getByText('札での作り方　4通り')).toBeVisible()
  await expect(modal).not.toContainText('覚えたい数')
  await expect(lookup).toBeVisible()
})

test('an old list bookmark opens the searchable book', async ({ page }) => {
  requireFeatures('stats')
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/math/lookup/QK')
  await expect(page.getByText('No.198', { exact: true })).toBeVisible()
  await page.goto('/#/stats/goals')
  await expect(page.getByRole('heading', { name: '自分の図鑑' })).toBeVisible()
  await page.getByLabel('数で絞り込み').fill('1213')
  await expect(page.locator('main button.item')).toContainText('1213')
  await expect(page.getByText(/この範囲で練習/)).toHaveCount(0)
  await mobileSize(page)
})

test('play a lesson, solve the alternate factorization and inspect the solution', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.goto('/#/learn/tutorial')
  await expect(page.getByLabel('お題の値')).toHaveText('7と8、素数はどちら？')
  await expect(page.getByText(/^手札\s*2枚$/)).toHaveCount(1)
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
  await button(page, '分解する').click()
  await select(page, '2')
  await button(page, '×').click()
  await select(page, '3')
  await button(page, '出す').click()
  await expect(page.getByText('正解です。')).toBeVisible()
  await expect(page.getByText('作者の想定手順')).toBeVisible()
  await expect(page.getByText('勝てる初手')).toBeVisible()
})

async function submitLesson(page: Page, keys: string) {
  await page.keyboard.type(keys)
  await button(page, '出す').click()
}

test('tutorial explains the count, field value and divisor without giving away the answer', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.goto('/#/learn/tutorial')
  const feedback = page.locator('main p[role="status"]')
  await button(page, '2. 同じ枚数で返す').click()
  await submitLesson(page, '7')
  await expect(feedback).toContainText('場と同じ2枚')
  await submitLesson(page, '79')
  await expect(feedback).toContainText('83より大きい素数を出す必要があります')
  await expect(feedback).not.toContainText('97')
  await button(page, 'ヒント').click()
  await expect(page.getByText(/97になります/)).toBeVisible()
  await button(page, '3. 絵札を使う').click()
  await submitLesson(page, 'kq')
  await expect(feedback).toHaveText('1312は素数ではありません。2で割り切れます。')
  await submitLesson(page, 'qk')
  await expect(page.getByLabel('お題の値')).toHaveText('1213')
  await button(page, '次へ').click()
  await button(page, 'パス').click()
  await button(page, '次へ').click()
  await button(page, '引く').click()
  await submitLesson(page, '7')
  await expect(page.getByText('正解です。')).toBeVisible()
})

test('tutorial compares the declared number and accepts different winning joker plays', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.goto('/#/learn/tutorial')
  await button(page, '6. ジョーカーを宣言する').click()
  await submitLesson(page, 'x9v8')
  await expect(page.getByText(/場の89より大きい素数/)).toBeVisible()
  await submitLesson(page, '9xv1')
  await expect(page.getByText('91は素数ではありません。7で割り切れます。')).toBeVisible()
  for (const [keys, number] of [
    ['9xvj', '911'],
    ['x9vt', '109'],
    ['x9vk', '139'],
    ['9xv7', '97'],
  ]) {
    await submitLesson(page, keys)
    await expect(page.getByText('正解です。')).toBeVisible()
    await expect(page.getByLabel('お題の値')).toHaveText(number)
    await expect(page.getByText(/進み具合.*1 \/ 10/)).toBeVisible()
    await button(page, 'もう一度').click()
  }
})

test('tutorial names the special plays for 57 and 1729', async ({ page }) => {
  requireFeatures('learn')
  await page.goto('/#/learn/tutorial')
  await button(page, '7. 57で場を流す').click()
  for (const pair of ['25', '27', '52', '72', '75']) {
    await submitLesson(page, pair)
    await expect(page.locator('main p[role="status"]')).toContainText(
      pair + 'は素数ではありません。',
    )
  }
  await select(page, '5')
  await select(page, '7')
  await button(page, '出す').click()
  await expect(page.getByText(/グロタンカットです/)).toContainText('続けて2を出せば上がれます')
  await button(page, '次へ').click()
  await submitLesson(page, '1')
  await expect(page.getByText(/1は素数でも合成数でもありません/)).toBeVisible()
  await submitLesson(page, '17')
  await expect(page.getByLabel('お題の値')).toHaveText('17')
  await button(page, 'もう一度').click()
  for (const card of ['A', '7', '2', '9']) await select(page, card)
  await button(page, '出す').click()
  await expect(page.getByText(/ラマヌジャン革命です/)).toBeVisible()
})

test('tutorial checks the equation, including the order of factors and composite exponents', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.goto('/#/learn/tutorial')
  await button(page, '9. 合成数出し').click()
  await submitLesson(page, '6')
  await expect(page.getByText(/6は素数ではありません/)).toContainText('分解する')
  await submitLesson(page, '6=3^2')
  await expect(page.getByText(/右辺の積は9です/)).toBeVisible()
  await submitLesson(page, '6=3*2')
  await expect(page.getByLabel('お題の値')).toHaveText('6 = 3 × 2')
  await button(page, '次へ').click()
  await submitLesson(page, '16=4^2')
  await expect(page.getByText(/4は素数ではありません。因数には素数/)).toBeVisible()
  await submitLesson(page, '16=2^4')
  await expect(page.getByLabel('お題の値')).toHaveText('16 = 2⁴')
  await expect(page.getByText('正解です。')).toBeVisible()
})

test('solo explains both races and starts each in one step', async ({ page }) => {
  requireFeatures('learn')
  const starts: boolean[] = []
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => {
      const { op, data } = JSON.parse(String(payload))
      if (op === 'learn.race') starts.push(data.daily)
    })
  })
  await page.goto('/#/learn/solo')
  const main = page.getByRole('main')
  await expect(main.getByRole('heading', { name: '一人で遊ぶ' })).toBeVisible()
  await expect(main.locator('a[href="#/learn/editor"]')).toHaveCount(0)
  await expect(main).toContainText('1枚引くと3秒、誤宣言すると10秒')
  await expect(main).toContainText('ランダムな11枚')
  await expect(main).toContainText('全員共通の11枚')
  await expect(main).toContainText('毎日0時（日本時間）')

  for (const [name, ranking] of [
    ['タイムアタック', '最速記録'],
    ['デイリーチャレンジ', '今日の順位'],
  ]) {
    await button(page, name + 'を開始').press('Enter')
    await expect(main.getByRole('heading', { name })).toBeVisible()
    await expect(main.locator('.card-btn[aria-pressed]')).toHaveCount(11)
    await expect(button(page, '開始')).toHaveCount(0)
    await page.goBack()
    await main.getByRole('link', { name: ranking }).click()
    await expect(main.getByRole('heading', { name: ranking })).toBeVisible()
    await expect(button(page, '開始')).toBeVisible()
    await page.goBack()
  }
  expect(starts).toEqual([false, true])
})

test('daily deal is playable and identical in isolated sessions', async ({ browser, page }) => {
  requireFeatures('learn')
  const other = await browser.newPage()
  try {
    await page.goto('/#/learn/daily')
    await other.goto('/#/learn/daily')
    for (const p of [page, other]) {
      await button(p, '開始').click()
      await expect(p.locator('main .card-btn[aria-pressed]')).toHaveCount(11)
    }
    const cards = (p: Page) =>
      p
        .locator('main .card-btn[aria-pressed] [role="img"]')
        .evaluateAll((items) => items.map((e) => e.getAttribute('aria-label')))
    expect(await cards(page)).toEqual(await cards(other))
    await button(page, '引く ＋3秒').click()
    await expect(page.locator('main .card-btn[aria-pressed]')).toHaveCount(12)
  } finally {
    await other.close()
  }
})

test('the daily challenge turns over at JST midnight without interrupting time trials', async ({
  page,
}) => {
  requireFeatures('learn')
  // Only the browser clock changes here. The real server-side rollover is
  // checked separately by the midnight browser suite.
  await page.clock.install({ time: new Date('2026-06-01T23:59:00+09:00') })
  await page.goto('/#/learn/daily')
  await button(page, '開始').click()
  await expect(page.locator('main .card-btn[aria-pressed]')).toHaveCount(11)
  await page.clock.fastForward(65000)
  await expect(page.getByText(/日本時間の0時を過ぎたため挑戦を終了/)).toBeVisible()
  await expect(button(page, '開始')).toBeVisible()
  await page.goto('/#/learn/time')
  await button(page, '開始').click()
  await expect(page.locator('main .card-btn[aria-pressed]')).toHaveCount(11)
  await page.clock.fastForward(86400000)
  await expect(page.locator('main .card-btn[aria-pressed]')).toHaveCount(11)
  await button(page, '引く ＋3秒').click()
  await expect(page.locator('main .card-btn[aria-pressed]')).toHaveCount(12)
})

test('a score with a draw and penalty can be checked and reopened on a server table', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.goto('/#/math/live')
  await button(page, '審判+記録').click()
  await page.getByLabel('フル数譜モード').check()
  await page.getByLabel('先手の初期手札').fill('4')
  await page.getByLabel('後手の初期手札').fill('A')
  await button(page, '対局を始める').click()
  await page.getByLabel('引いた札').fill('2')
  for (const value of ['24', '43', '2']) {
    await page.getByLabel('宣言された数または式').fill(value)
    await button(page, '判定する').click()
    if (value === '24') await page.getByLabel('ペナルティの札').fill('3')
    if (value === '2') await page.getByLabel('上がり', { exact: true }).check()
    await button(page, '記録する').click()
    if (value !== '2') await button(page, 'パスを記録').click()
  }
  await page.getByText('数譜から復習・検討').click()
  await button(page, '手順を再現').click()
  await expect(page.getByText('6 / 6手を再現しました。')).toBeVisible()
  await button(page, '1手目の後を検討').click()
  await expect(page.getByText('1 / 6手', { exact: true })).toBeVisible()
  await button(page, '1手進む').click()
  await expect(page.getByText('2 / 6手', { exact: true })).toBeVisible()
  await page.getByRole('link', { name: '元の数譜に戻る' }).click()
  await expect(page.getByText('6 / 6手を再現しました。')).toBeVisible()
})

test('the position editor uses independent server trials for analysis and candidate checks', async ({
  page,
}) => {
  requireFeatures('learn')
  const commands: string[] = []
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => {
      const { op, data } = JSON.parse(String(payload))
      if (op === 'trial.run') commands.push(data.command.op)
      if (op === 'trial.close') commands.push('close')
    })
  })
  await page.goto('/#/learn/editor')
  await button(page, 'ここから手を試す').click()
  await expect(page.getByLabel('自動で進める手数')).toBeVisible()
  await button(page, '候補手').click()
  await page.getByText('札を選んで並べ方を調べる').click()
  const choices = page.locator('details[open] .cards button[aria-pressed]')
  await choices.nth(0).click()
  await choices.nth(1).click()
  await button(page, '2通りを調べる').click()
  await expect(page.getByText('2通りをすべて確認しました。')).toBeVisible()
  await expect(page.getByText('0 / 0手', { exact: true })).toBeVisible()
  await button(page, 'botで1手').click()
  await expect(page.getByText('1 / 1手', { exact: true })).toBeVisible()
  await button(page, '1手戻す').click()
  await expect(page.getByText('0 / 1手', { exact: true })).toBeVisible()
  await button(page, '1手進む').click()
  await expect(page.getByText('1 / 1手', { exact: true })).toBeVisible()
  await button(page, '編集に戻る').click()
  await expect
    .poll(() => commands)
    .toEqual([
      'position',
      'analyze',
      'position',
      'probe',
      'close',
      'auto',
      'analyze',
      'seek',
      'analyze',
      'replay',
      'analyze',
      'close',
    ])
})

test('rule comparison keeps both orders, checks expectations and opens the chosen trial', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({ theme: 'dark', textSize: 140, cardSize: 140 }),
    ),
  )
  const batches: string[][] = []
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => {
      const { op, data } = JSON.parse(String(payload))
      if (op === 'trial.run' && data.command.op === 'compare')
        batches.push(
          data.command.samples.map((s: { action: { cards: string[] } }) =>
            s.action.cards.map((c) => c[0]).join(''),
          ),
        )
    })
  })
  await page.goto('/#/learn/editor')
  await button(page, 'ここから手を試す').click()
  await button(page, '候補手').click()
  await page.getByText('札を選んで並べ方を調べる').click()
  const choices = page.locator('details[open] .cards button[aria-pressed]')
  await choices.nth(0).click()
  await choices.nth(1).click()
  await button(page, '2通りを調べる').click()
  await page.getByText('並べ方を選んでルール比較へ').click()
  await button(page, 'すべて選ぶ').click()
  await button(page, '選んだ2件を確認').click()
  await button(page, '2件を比較').press('Enter')
  const first = page.getByRole('region', { name: '1件目' })
  const second = page.getByRole('region', { name: '2件目' })
  await expect(first).toContainText('57')
  await expect(second).toContainText('75')
  await expect(first).toContainText('期待どおり')
  await expect(second).toContainText('期待どおり')
  expect(batches).toEqual([['57', '75']])
  for (const width of [360, 767, 768, 1280]) {
    await page.setViewportSize({ width, height: 800 })
    await mobileSize(page)
  }
  await first.getByLabel('期待結果').selectOption('cut')
  await button(page, 'ルールを調整').click()
  await page.getByLabel('57で場を流す').uncheck()
  await expect(first).toHaveCount(0)
  await button(page, '再比較').click()
  await expect(first).toContainText('期待と異なります')
  await expect(second).toContainText('期待どおり')
  await second.getByRole('button', { name: 'この手を試す' }).click()
  await expect(page.getByLabel('試し対局の操作')).toBeVisible()
  await button(page, '比較に戻る').click()
  await expect(first.getByLabel('期待結果')).toHaveValue('cut')
  expect(batches).toEqual([
    ['57', '75'],
    ['57', '75'],
  ])
})

test('rule comparison reconstructs the selected turns and respects omitted expectations', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.goto('/#/learn/editor')
  await button(page, 'ここから手を試す').click()
  await page.locator('button[data-rank="5"]').click()
  await page.locator('button[data-rank="7"]').click()
  await button(page, '出す').click()
  await expect(page.getByText('1 / 1手', { exact: true })).toBeVisible()
  await page.locator('button[data-rank="3"]').click()
  await button(page, '出す').click()
  await expect(page.getByText('2 / 2手', { exact: true })).toBeVisible()
  await button(page, '手順').click()
  await page.getByText('複数の手をルール比較へ').click()
  await button(page, 'すべて選ぶ').click()
  await button(page, '選んだ2件を確認').click()
  await page.getByLabel('元の受理・誤宣言・拒否を期待結果にする').uncheck()
  await button(page, '保存せずに2件を比較').click()
  const first = page.getByRole('region', { name: '1件目' })
  const last = page.getByRole('region', { name: '2件目' })
  await expect(first).toContainText('手札3枚')
  await expect(first).toContainText('場流し')
  await expect(last).toContainText('手札1枚')
  await expect(first.getByLabel('期待結果')).toHaveValue('')
  await expect(last.getByLabel('期待結果')).toHaveValue('')
  await last.getByLabel('期待結果').selectOption('accept')
  await expect(last).toContainText('期待どおり')
  await button(page, 'ルールを編集').click()
  await expect(page.getByLabel('配札枚数', { exact: true })).toHaveValue('11')
})

test('verifies the editor, solves as a human and saves unverified drafts', async ({ page }) => {
  requireFeatures('learn')
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/learn/editor')
  await button(page, '必勝手順を検証').click()
  await expect(page.getByText('必勝手順を確認しました。')).toBeVisible()
  await expect(button(page, '公開')).toBeDisabled()
  await expect(button(page, '公開')).toHaveAccessibleDescription(/登録またはログイン/)
  await page.getByLabel('自分の手札（第1席）').fill('4')
  await button(page, '必勝手順を検証').click()
  await expect(page.getByText(/必勝手順はありません/)).toBeVisible()
  await expect(page.getByText('この端末の下書き（1件）')).toBeVisible()
  await mobileSize(page)
  await page.goto('/#/learn/puzzles/cut')
  await expect(page.getByRole('heading', { name: 'CPUの手札' })).toBeVisible()
  await expect(page.getByRole('group', { name: 'CPUの公開手札' })).toBeVisible()
  await expect(page.getByRole('img', { name: /K$/ })).toHaveCount(1)
  await expect(page.getByRole('heading', { name: /山札.*なし/ })).toBeVisible()
  await expect(page.getByText(/山札\s*0枚/)).toHaveCount(0)
  await select(page, '5')
  await select(page, '7')
  await button(page, '出す').click()
  await expect(page.getByText('場流し', { exact: true })).toBeVisible()
  await select(page, '3')
  await button(page, '出す').click()
  await expect(page.getByText('正解です。', { exact: true })).toBeVisible()
  await mobileSize(page)
})

test('filter the official lessons by book or rule and see a hint on a phone', async ({ page }) => {
  requireFeatures('learn')
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/learn/puzzles')
  await button(page, '公式').click()
  await expect(page.getByRole('columnheader')).toHaveText(['作品', 'レート', '正解者'])
  await expect(page.locator('main tbody tr')).toHaveCount(50)
  await expect(page.getByText('今日の問題', { exact: true })).toHaveCount(1)
  await mobileSize(page)
  await button(page, '検索・並べ替え').click()
  await expect(page.getByRole('combobox', { name: '並び順' }).locator('option')).toHaveText([
    '問題レートが低い順',
    '正解者が多い順',
  ])
  const books = page.getByRole('combobox', { name: '作品集' })
  await books.selectOption('official/6　1001チェック')
  await expect(page.locator('main tbody tr')).toHaveCount(4)
  await books.selectOption('')
  await page.getByRole('combobox', { name: 'ルール' }).selectOption('semiprime')
  await expect(page.locator('main tbody tr')).toHaveCount(3)
  await page.getByRole('link', { name: '偶数の半素数' }).click()
  await button(page, 'ヒントを見る').click()
  await expect(button(page, 'ヒントを閉じる')).toHaveAttribute('aria-expanded', 'true')
  await expect(page.getByLabel('この手を復習')).toHaveCount(0)
  await select(page, 'T')
  await select(page, '6')
  await button(page, '出す').click()
  await expect(page.getByText('正解です。', { exact: true })).toBeVisible()
  await mobileSize(page)
})

async function registerAuthor(page: Page, user: string) {
  await page.goto('/#/user/register')
  await page.getByLabel('表示名', { exact: true }).fill(user)
  await page.getByLabel('ユーザーID', { exact: true }).fill(user)
  await page.getByLabel('メールアドレス', { exact: true }).fill(user + '@example.invalid')
  await page.getByLabel('パスワード', { exact: true }).fill(crypto.randomUUID())
  await button(page, '登録する').click()
  await expect(page.locator('header')).toContainText(user)
}

test('copying official rules opens the named preset version with the current seat count', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.goto('/#/learn/editor')
  await button(page, '配札・判定を変更').click()
  await button(page, 'ルールだけを複製して編集').click()
  await expect(page).toHaveURL(/#\/rules\/compose\/standard\/v1\/2$/)
  await expect(page.getByRole('heading', { name: '素数大富豪（標準） v1' })).toBeVisible()
  await expect(page.getByRole('spinbutton', { name: '人数', exact: true })).toHaveValue('2')
})

test('shared positions pin the preset version and reject invalid CPU hands', () => {
  const original = portable(defaults(2))
  const read = (data: unknown) => importSetup(JSON.stringify(data), 2)
  expect(read(original).data.settings.presetVersion).toBe('v1')
  for (const presetVersion of [undefined, 'v2']) {
    expect(() => read({ ...original, presetVersion })).toThrow()
  }
  expect(() => read({ ...original, noCpuTurn: true })).toThrow()
})

test('the editor excludes the CPU hand from card placement, the limit and shared positions', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.v1.prefs',
      JSON.stringify({ textSize: 140, cardSize: 140, theme: 'dark' }),
    ),
  )
  await page.setViewportSize({ width: 767, height: 860 })
  await page.goto('/#/learn/editor')
  const toggle = page.getByRole('checkbox', { name: 'CPUに手番を渡したら負け' })
  await page.getByLabel('自分の手札（第1席）').fill('3')
  await page.getByLabel('山札（左から引く順）').fill('4'.repeat(15))
  await page.getByLabel('CPUの手札（第2席）').fill('K')
  await expect(page.getByText('計17枚', { exact: true })).toBeVisible()
  await toggle.press('Space')
  await expect(toggle).toBeFocused()
  await expect(page.getByText('計16枚', { exact: true })).toBeVisible()
  await expect(page.getByLabel('追加先')).toHaveValue('0')
  await page.getByTitle('第1席の1枚目').click()
  await expect(page.getByLabel('移動先').locator('option')).toHaveText(['山札', '場'])
  await button(page, '必勝手順を検証').click()
  await expect(page.getByText('必勝手順を確認しました。')).toBeVisible()
  await page.getByText('配置の共有・読み込み').click()
  await button(page, '配置のリンクを作る').click()
  const link = await page.getByLabel('配置のリンク', { exact: true }).inputValue()
  const data = JSON.parse(Buffer.from(link.split('/').at(-1)!, 'base64url').toString())
  expect(data.hands).toEqual(['3', ''])
  expect(data.presetVersion).toBe('v1')
  expect(data.noCpuTurn).toBe(true)
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 860 })
    await mobileSize(page)
  }
  await button(page, '元に戻す').click()
  await expect(page.getByLabel('CPUの手札（第2席）')).toHaveValue('K')
  await button(page, 'やり直す').click()
  await expect(toggle).toBeChecked()
  await expect(page.getByLabel('CPUの手札（第2席）')).toHaveCount(0)
})

test('keep-turn puzzles have no CPU hand and end as soon as the turn changes', async ({ page }) => {
  requireFeatures('learn')
  await page.setViewportSize({ width: 360, height: 800 })
  await registerAuthor(page, 'keep' + crypto.randomUUID().slice(0, 8))
  await page.goto('/#/learn/editor')
  const rule = 'CPUに手番を渡したら負け'
  const toggle = page.getByRole('checkbox', { name: rule })
  const cpu = page.getByLabel('CPUの手札（第2席）')
  const publish = button(page, '公開')
  const title = '手番を守る'
  await expect(toggle).not.toBeChecked()
  await expect(page.locator('label.check + .zone').getByLabel('CPUの手札（第2席）')).toBeVisible()
  await page.getByLabel('自分の手札（第1席）').fill('25')
  await cpu.fill('4')
  await button(page, '必勝手順を検証').click()
  await expect(publish).toBeDisabled()
  await expect(publish).toHaveAccessibleDescription('題名を入力してください。')
  await expect(page.locator('#publish-reason + button')).toHaveText('公開')
  await page.getByLabel('題名').fill(title)
  await expect(publish).toBeEnabled()
  await expect(page.locator('#publish-reason')).toHaveCount(0)
  await toggle.press('Space')
  await expect(publish).toHaveCount(0)
  await expect(cpu).toHaveCount(0)
  await expect(page.getByLabel('追加先').locator('option')).toHaveText(['第1席', '山札', '場'])
  await expect(page.getByText('計2枚', { exact: true })).toBeVisible()
  await toggle.uncheck()
  await expect(cpu).toHaveValue('4')
  await cpu.fill('')
  await toggle.check()
  await button(page, '必勝手順を検証').click()
  await expect(page.getByText(/CPUに手番を渡さずに上がる手順はありません/)).toBeVisible()
  await button(page, '新規').click()
  await expect(toggle).not.toBeChecked()
  await page.getByText('この端末の下書き（1件）').click()
  await button(page, title).click()
  await expect(toggle).toBeChecked()
  await expect(cpu).toHaveCount(0)
  await page.getByLabel('自分の手札（第1席）').fill('573')
  await button(page, '必勝手順を検証').click()
  await expect(page.getByText('手番を渡さずに上がる手順')).toBeVisible()
  await button(page, '検証手順を卓で見る').click()
  await expect(page.getByText('0 / 2手', { exact: true })).toBeVisible()
  await page.getByText('手札の推移と行動の内訳').click()
  await expect(page.getByLabel('手札の推移を見る人').locator('option')).toHaveText(['第1席'])
  await button(page, '編集に戻る').click()
  await mobileSize(page)
  await publish.click()
  await page.getByRole('link', { name: '詰め素数大富豪の一覧' }).click()
  const row = page.getByRole('row').filter({ hasText: title })
  await expect(row).toContainText(rule)
  await mobileSize(page)
  await row.getByRole('link', { name: title }).click()
  await expect(page.getByText(rule, { exact: true })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'CPUの手札' })).toHaveCount(0)
  await expect(page.getByRole('group', { name: 'CPUの公開手札' })).toHaveCount(0)
  await expect(page.locator('main .person')).toHaveCount(1)
  await expect(page.getByRole('heading', { name: /山札/ })).toBeVisible()
  await select(page, '3')
  await button(page, '出す').click()
  await expect(page.getByText('CPUに手番が移ったため、負けです。')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'CPUの手札' })).toHaveCount(0)
  await expect(page.getByRole('table', { name: '自分とCPUの手順' }).getByRole('row')).toHaveCount(1)
  await expect(page.getByText('手番を渡さずに上がる手順')).toBeVisible()
  await mobileSize(page)
  await button(page, 'もう一度').click()
  await select(page, '5')
  await select(page, '7')
  await button(page, '出す').click()
  await expect(page.getByText('場流し', { exact: true })).toBeVisible()
  await select(page, '3')
  await button(page, '出す').click()
  await expect(page.getByText('正解です。', { exact: true })).toBeVisible()
  await button(page, '局面を編集').click()
  await expect(toggle).toBeChecked()
  await expect(cpu).toHaveCount(0)
})

test('classic puzzles preserve suits in the actual moves and solution and keep strengths out of the book', async ({
  page,
}) => {
  requireFeatures('learn', 'stats')
  await page.setViewportSize({ width: 360, height: 800 })
  await registerAuthor(page, 'suit' + crypto.randomUUID().slice(0, 8))
  await page.goto('/#/learn/editor')
  await page.getByRole('combobox', { name: 'ルール' }).selectOption('classic')
  await page.getByLabel('自分の手札（第1席）').fill('8s 8h 9s Ts')
  await page.getByLabel('CPUの手札（第2席）').fill('2')
  await page.getByLabel('場にある札').fill('7d')
  await page.getByLabel('題名').fill('階段を残す')
  await button(page, '必勝手順を検証').click()
  await expect(page.getByText('♥8', { exact: true })).toBeVisible()
  await button(page, '公開').click()
  await select(page, 'スペード8')
  await button(page, '出す').click()
  await expect(page.getByText('捨て札', { exact: true })).toHaveCount(0)
  await button(page, '解答を見る').click()
  await button(page, '解答を見る').click()
  await expect(page.getByText('♥8', { exact: true })).toBeVisible()
  await expect(page.getByRole('table', { name: '自分とCPUの手順' })).toContainText('♠8')
  await mobileSize(page)
  await page.goto('/#/stats/book')
  await page.getByLabel('出会い方').selectOption('learn')
  await expect(page.locator('main button.item')).toHaveCount(0)
})

test('restart a lost puzzle without rating the second attempt', async ({ page }) => {
  requireFeatures('learn')
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/learn/puzzles/cut')
  await select(page, '3')
  await button(page, '出す').click()
  await expect(page.getByText('CPUの勝ちです。', { exact: true })).toBeVisible()
  await expect(page.getByText('双方が最善を尽くすと')).toBeVisible()
  await expect(page.locator('main')).not.toContainText('復習')
  await page.reload()
  await expect(page.getByText('CPUの勝ちです。', { exact: true })).toBeVisible()
  await button(page, 'もう一度').click()
  await expect(page).toHaveURL(/#\/learn\/puzzles\/cut$/)
  await select(page, '5')
  await select(page, '7')
  await button(page, '出す').click()
  await expect(page.getByText('場流し', { exact: true })).toBeVisible()
  await select(page, '3')
  await button(page, '出す').click()
  await expect(page.getByText('正解です。', { exact: true })).toBeVisible()
  await expect(page.getByText(/自分のレート/)).toHaveCount(0)
  await mobileSize(page)
})

test('reveal the solution after a draw and an incorrect declaration', async ({ page }) => {
  requireFeatures('learn')
  await page.goto('/#/learn/puzzles/detour')
  await button(page, '引く').click()
  await select(page, '2')
  await select(page, '4')
  await button(page, '出す').click()
  await expect(page.getByText('誤宣言', { exact: true })).toBeVisible()
  await button(page, '解答を見る').click()
  await button(page, '解答を見る').click()
  await expect(page.getByText('解答を表示しました。')).toBeVisible()
  await expect(page.getByRole('table', { name: '自分とCPUの手順' })).toContainText('2を引く')
  await expect(page.getByText('双方が最善を尽くすと')).toBeVisible()
})

test('tutorial runs 1001 and 2001 checks on the same number', async ({ page }) => {
  requireFeatures('learn')
  await page.goto('/#/learn/tutorial')
  await button(page, '判定のコツ').click()
  await expect(page.getByText('何を残すか')).toHaveCount(0)
  await expect(page.getByText(/7で割り切れるので合成数/)).toBeVisible()
  await button(page, '答えを確認').click()
  await expect(page.getByText('合成数', { exact: true })).toBeVisible()
  await button(page, '4117').press('Enter')
  await expect(page.getByText('117 × 2 − 4 = 230')).toBeVisible()
  await expect(page.getByText('23で割り切れるので合成数です。')).toBeVisible()
  const input = page.getByLabel('2〜22桁の整数または札')
  await input.fill('2117')
  await expect(page.getByText('29で割り切れるので合成数です。')).toBeVisible()
  await input.fill('23')
  await expect(page.getByText(/割り切れるので合成数/)).toHaveCount(0)
  await input.fill('1234567890123456789001')
  await expect(page.getByText('1 × 2 − 1234567890123456789 = -1234567890123456787')).toBeVisible()
})

test('a joker can declare zero inside a number and a thirteen-card solution fits a phone', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/learn/puzzles/wild-zero')
  await expect(button(page, '出す')).toBeVisible()
  await page.keyboard.type('xv4')
  await expect(page.getByRole('combobox', { name: '1枚目のX' })).toHaveValue('4')
  await page.keyboard.press('Escape')
  await page.keyboard.type('3xv07')
  await expect(page.getByRole('combobox', { name: '2枚目のX' })).toHaveValue('0')
  await button(page, '出す').click()
  await expect(page.getByText('正解です。', { exact: true })).toBeVisible()
  await expect(page.getByRole('table', { name: '自分とCPUの手順' })).toContainText('3X7')
  await page.goto('/#/learn/puzzles/long-power')
  await button(page, '解答を見る').click()
  await button(page, '解答を見る').click()
  await expect(page.getByText(/左辺の13131312を48で割る/)).toBeVisible()
  await mobileSize(page)
})

test('broadcasts only the verdict and clocks to a second browser', async ({ page, browser }) => {
  const mirror = await browser.newPage()
  try {
    await page.goto('/#/math/live')
    await button(page, '対局を始める').click()
    await expect(button(page, 'リンクを作る')).toBeVisible()
    await button(page, 'リンクを作る').click()
    const link = page.locator('main a[href*="/math/mirror/"]')
    await expect(link).toBeVisible()
    await mirror.goto((await link.getAttribute('href'))!)
    await expect(mirror.getByText('判定待ち')).toBeVisible()
    await page.getByLabel('宣言された数または式').fill('QK')
    await button(page, '判定する').click()
    await expect(mirror.getByText('1213', { exact: true })).toBeVisible()
    await expect(mirror.getByRole('heading', { name: '素数', exact: true })).toBeVisible()
    await expect(mirror.getByText('先手', { exact: true })).toHaveCount(0)
    await button(page, '共有を停止').click()
    await expect(mirror.getByRole('alert')).toContainText('ミラーが見つかりません')
  } finally {
    await mirror.close()
  }
})

test('registered players can publish puzzles and reveal another author’s solution', async ({
  page,
  browser,
}) => {
  requireFeatures('learn')
  const other = await browser.newPage()
  const session = Math.random().toString(36).slice(-8)
  try {
    for (const [p, name] of [
      [page, 'author'],
      [other, 'guest'],
    ] as const) {
      const handle = name + session
      await p.goto('/#/user/register')
      await p.getByLabel('表示名', { exact: true }).fill(handle)
      await p.getByLabel('ユーザーID', { exact: true }).fill(handle)
      await p.getByLabel('メールアドレス', { exact: true }).fill(handle + '@example.invalid')
      await p.getByLabel('パスワード', { exact: true }).fill(crypto.randomUUID())
      await button(p, '登録する').click()
      await expect(p).toHaveURL(/#\/user$/)
      await expect(p.locator('header')).toContainText(handle)
    }
    await page.goto('/#/learn/editor')
    await page.getByLabel('題名').fill('公開テスト' + session)
    await page.getByLabel('想定手順・解説').fill('57を使ってください。')
    await button(page, '必勝手順を検証').click()
    await button(page, '公開').click()
    await expect(page).toHaveURL(/#\/learn\/puzzles\/[a-z0-9]+/)
    await other.goto(page.url())
    await expect(other.getByText('公開テスト' + session)).toBeVisible()
    await expect(other.getByText('57を使ってください。')).toHaveCount(0)
    await button(other, '解答を見る').click()
    await button(other, '解答を見る').click()
    await expect(other.getByText('57を使ってください。')).toBeVisible()
    await expect(other.getByLabel('作品の評価')).toHaveCount(0)
    await expect(button(other, '評価する')).toHaveCount(0)
  } finally {
    await other.close()
  }
})

test('local judging and score entry work without connectivity', async ({ context, page }) => {
  await page.goto('/#/math/live')
  await page.getByLabel('判定するたびに時計を切り替える').uncheck()
  await button(page, '対局を始める').click()
  await page.getByLabel('宣言された数または式').fill('QK')
  await button(page, '判定する').click()
  await expect(page.getByText('1213', { exact: true })).toBeVisible()
  const installed = await page.evaluate(async () => {
    if (!(await navigator.serviceWorker?.getRegistration())) return false
    await navigator.serviceWorker.ready
    return true
  })
  if (process.env.QK_EXPECT_PWA) expect(installed).toBe(true)
  try {
    await context.setOffline(true)
    if (installed) await page.reload()
    await button(page, '設定に戻る').click()
    await button(page, '審判+記録').click()
    await button(page, '対局を始める').click()
    await page.getByLabel('宣言された数または式').fill('6=2*3')
    await button(page, '判定する').click()
    await expect(page.getByText('正しい合成数出し')).toBeVisible()
    await button(page, '記録する').click()
    await expect(page.locator('main pre')).toContainText('先手:6=2*3')
    if (installed) {
      await page.goto('/#/math/lookup/QK')
      await expect(page.getByText('No.198')).toBeVisible()
      await page.goto('/#/math/hand/2357')
      await expect(page.locator('.best strong.number')).toHaveText(['57', '23'])
    }
  } finally {
    await context.setOffline(false)
  }
})

test('position editor shows rules next to the deck and preserves the cards when closing', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.setViewportSize({ width: 1280, height: 820 })
  await page.goto('/#/learn/editor')
  const hand = page.getByLabel('自分の手札（第1席）')
  const initial = await hand.inputValue()
  await button(page, '配札・判定を変更').click()
  const settings = await page.getByLabel('公式プリセット').boundingBox()
  const decks = await page.getByLabel('デッキ数').boundingBox()
  expect(settings!.x + settings!.width).toBeLessThan(decks!.x)
  await page.getByRole('checkbox', { name: '半素数', exact: true }).check()
  await page.setViewportSize({ width: 360, height: 820 })
  await mobileSize(page)
  await button(page, '設定を閉じる').click()
  await expect(hand).toHaveValue(initial)
  await button(page, 'ルールの詳細').click()
  await expect(page.getByRole('dialog').getByText('素数・半素数', { exact: true })).toBeVisible()
})

test('permutations show the ten largest distinct primes and explain empty results', async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/math')
  const input = page.getByLabel('数または式')
  const results = page.locator('main .permutation')
  const values = results.locator('button, strong')
  await input.fill('1779K')
  await input.press('Enter')
  await expect(values).toHaveText([
    '971713',
    '971371',
    '917713',
    '913771',
    '913177',
    '797131',
    '791317',
    '791137',
    '779131',
    '719713',
  ])
  await expect(results).toContainText('97A7K')
  await expect(results).toContainText('ほか13通り（全23通り）')
  await values.first().press('Enter')
  await expect(input).toHaveValue('97A7K')
  await expect(results.locator('strong')).toHaveText('971713')
  await expect(values).toHaveCount(10)
  await input.fill('1579')
  await expect(results).toContainText('全10通り')
  await expect(values).toHaveCount(10)
  await expect(results).not.toContainText('ほか')
  await input.fill('1J37')
  await input.press('Enter')
  await expect(values).toHaveText(['13711', '11731', '11317', '11173'])
  for (const [number, reason] of [
    ['25Q', '2または5の倍数です'],
    ['57', '3の倍数です'],
    ['49', '素数になりません'],
  ]) {
    await input.fill(number)
    await input.press('Enter')
    await expect(results.locator('p')).toHaveText(reason)
    await expect(values).toHaveCount(0)
  }
  await mobileSize(page)
})

test('three calculator tabs and tournament-only verdicts', async ({ page }) => {
  await page.goto('/#/math/lookup/A23456789TJQK')
  const tabs = page.locator('main nav[aria-label="素数判定"]')
  await expect(tabs.getByRole('link')).toHaveText(['素数判定', '手札から探す', '対局支援'])
  await expect(tabs.locator('[aria-current]')).toHaveText('素数判定')
  const permutations = page.locator('main .permutation')
  await expect(permutations).toContainText('98765432131121011')
  await expect(permutations.locator('p')).toHaveText('ほか')
  const input = page.getByLabel('数または式')
  await input.fill('57')
  await input.press('Enter')
  await expect(permutations).toContainText('3の倍数です')
  await expect(page.getByText('グロタンカット', { exact: true })).toBeVisible()
  const details = page.getByLabel('詳細を表示')
  await details.uncheck()
  await expect(page.getByRole('heading', { name: '合成数', exact: true })).toBeVisible()
  await expect(page.locator('main')).not.toContainText(
    /並べ替え|履歴|次の素数|グロタンカット|札での作り方/,
  )
  await input.fill('6X7')
  await input.press('Enter')
  await expect(page.getByRole('alert')).toContainText('宣言した値')
  await expect(page.locator('main table')).toHaveCount(0)
  await page.goto('/#/math/check/Q%3D3*4')
  await expect(details).not.toBeChecked()
  await expect(page.getByText('式が正しくありません')).toBeVisible()
  await expect(page.locator('main')).not.toContainText(/右辺の積|素因数に分けて|左辺を調べる/)
  await page.reload()
  await expect(details).not.toBeChecked()
  await details.check()
  await expect(page.locator('main')).toContainText('4 は素数ではありません')
  await tabs.getByRole('link', { name: '手札から探す' }).click()
  await expect(tabs.locator('[aria-current]')).toHaveText('手札から探す')
  await expect(details).toHaveCount(0)
  await expect(page.getByLabel('リアルタイムモード')).toHaveCount(0)
  await expect(page.locator('main .output')).toBeEmpty()
  await expect(page.locator('main')).not.toContainText(/入力例|1文字ずつ入力/)
})
