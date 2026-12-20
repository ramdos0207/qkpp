import { requireFeatures } from './features'
import { expect, test, type Page } from '@playwright/test'
import AxeBuilder from '@axe-core/playwright'
import { readFile } from 'node:fs/promises'
import { randomUUID } from 'node:crypto'
import { examples, judge, selectRound, type RecordOfStudy } from '../src/numbers/recall'
import { questions, topics, type Question } from '../src/numbers/recall-cards'
import type { Request } from '../src/numbers/compute'
import type { Action } from '../src/rules/types'

// Exercise exactly the same worker ABI as production, with an independent
// exhaustive oracle below. All questions have at most five cards.
async function calculator() {
  const { instance } = await WebAssembly.instantiate(
    await readFile(new URL('../public/qk_math.wasm', import.meta.url)),
  )
  const api = instance.exports as {
    memory: WebAssembly.Memory
    prepare: (length: number) => number
    run: () => number
    result: () => number
  }
  return async function math<T>(request: Request): Promise<T> {
    const bytes = new TextEncoder().encode(JSON.stringify(request))
    const ptr = api.prepare(bytes.length)
    new Uint8Array(api.memory.buffer, ptr, bytes.length).set(bytes)
    const len = api.run()
    const result = JSON.parse(
      new TextDecoder().decode(new Uint8Array(api.memory.buffer, api.result(), len)),
    )
    if (result.error) throw new Error(result.error)
    return result
  }
}

function value(cards: string) {
  return Number(Array.from(cards, (c) => '0A23456789TJQK'.indexOf(c)).join(''))
}
function prime(n: number) {
  for (let d = 2; d * d <= n; d++) if (!(n % d)) return false
  return n > 1
}
function action(code: string): Action {
  const [left, rhs] = code.split('=')
  return {
    type: 'play',
    cards: Array.from(left),
    factors:
      rhs?.split('*').map((term) => {
        const [base, power, ...tower] = term.split('^')
        return { cards: [...base], exponent: [...(power ?? '')], tower: tower.map((n) => [...n]) }
      }) || [],
  }
}
function legal(q: Question, code: string) {
  const [left, rhs] = code.split('=')
  const n = value(left)
  const f = value(q.field)
  if (q.topic === 'reverse' ? n >= f : n <= f) return false
  if (!rhs) return prime(n) || n === 57 || n === 1729
  let product = 1
  let count = 0
  for (const part of rhs.split('*')) {
    const [base, ...levels] = part.split('^').map(value)
    if (!prime(base) || levels.some((n) => n < 2)) return false
    const exponent = levels.reduceRight((e, n) => n ** e, 1)
    count += exponent
    product *= base ** exponent
  }
  return count >= 2 && product === n
}

function declarations(q: Question) {
  const options = new Set<string>()
  function append(text: string, rest: string, depth = 0) {
    if (text.length >= q.field.length) options.add(text)
    for (const c of new Set(rest)) {
      const next = rest.replace(c, '')
      if (text.length < q.field.length) append(text + c, next)
      else if (text.length === q.field.length) append(text + '=' + c, next)
      else {
        append(text + c, next, depth)
        append(text + '*' + c, next)
        if (depth < 3) append(text + '^' + c, next, depth + 1)
      }
    }
  }
  append('', q.hand)
  return options
}

test('all 50 recall hands have legal fields and accept every alternative, including equations', async () => {
  const math = await calculator()
  expect(new Set(questions.map((q) => q.id)).size).toBe(50)
  for (const q of questions) {
    expect(q.field + q.hand).toMatch(/^[A2-9TJQK]+$/)
    expect(prime(value(q.field)), q.id).toBe(true)
    for (const c of new Set(q.field + q.hand))
      expect((q.field + q.hand).split(c).length - 1, q.id).toBeLessThanOrEqual(4)
    const valid = new Set<string>()
    for (const code of declarations(q)) {
      const expected = legal(q, code)
      const result = await judge(q, action(code), math)
      if (result.valid !== expected) throw Error(q.id + ' ' + code + ' ' + JSON.stringify(result))
      if (!expected) continue
      valid.add(code)
      // No legal equation may be hidden behind a disabled operator bar.
      if (code.includes('=')) expect(q.topic, q.id).toBe('factors')
      if (q.topic === 'even') expect([...code].filter((c) => '2468TQ'.includes(c)).length).toBe(2)
    }
    expect(valid.has(q.example), q.id + ' ' + q.example).toBe(true)
    const choices = await examples(q, math)
    for (const choice of choices) expect(valid.has(choice), q.id + ' ' + choice).toBe(true)
    const numbers = (moves: Iterable<string>) =>
      new Set(Array.from(moves, (m) => value(m.split('=')[0])))
    expect(numbers(choices), q.id).toEqual(numbers(valid))
  }
})

test('rotating and mixed rounds cover all skills without repeating unseen hands', () => {
  const memory: RecordOfStudy = {}
  for (let i = 0; i < 10; i++) {
    const round = selectRound('mix', memory)
    expect(round.map((q) => q.topic)).toEqual(Object.keys(topics))
    for (const q of round) {
      expect(memory[q.id]).toBeUndefined()
      memory[q.id] = { at: i, first: i !== 4 }
    }
  }
  expect(selectRound('mix', memory, true)).toEqual(selectRound('mix', memory))
  expect(selectRound('even', memory, true)).toHaveLength(1)
})

const button = (page: Page, name: string) =>
  page.locator('main').getByRole('button', { name, exact: true })
async function play(page: Page, code: string) {
  for (const c of code) {
    const op = ({ '=': '分解する', '*': '×', '^': '指数' } as Record<string, string>)[c]
    if (op) await button(page, op).click()
    else
      await page
        .locator('main button[aria-pressed="false"]')
        .filter({ has: page.getByRole('img', { name: c, exact: true }) })
        .first()
        .click()
  }
  await button(page, '出す').click()
}
async function mobile(page: Page) {
  expect(
    await page.locator('html').evaluate((e) => e.scrollWidth - e.clientWidth),
  ).toBeLessThanOrEqual(1)
}

test('five short turns, feedback, replaying missed hands and learning-only discoveries', async ({
  page,
}) => {
  requireFeatures('learn', 'stats')
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/learn')
  await page.getByRole('link', { name: '手札から出す練習', exact: true }).click()
  await play(page, '4')
  await expect(page.getByText(/場と同じ2枚にしてください/)).toBeVisible()
  await play(page, '45')
  await expect(page.getByText(/45は合成数/)).toBeVisible()
  await play(page, '57')
  await expect(page.getByText('57で場を流す')).toBeVisible()
  await button(page, '47').click()
  const choices = page.getByRole('region', { name: '出せる手' })
  await expect(choices.getByRole('img', { name: '4' })).toBeVisible()
  const rest = choices.getByRole('group', { name: '残る札' })
  await expect(rest.getByRole('img', { name: '5' })).toBeVisible()
  await expect(rest.getByRole('img', { name: '8' })).toBeVisible()
  await button(page, '暗記リストに追加').click()
  await expect(page.getByRole('link', { name: '暗記リストを開く' })).toBeVisible()
  await mobile(page)
  await button(page, '次の問題').click()
  await button(page, 'ヒントを見る').click()
  await play(page, '73')
  await button(page, '次の問題').click()
  await button(page, '答えを見る').click()
  await expect(page.getByText(/89を出すと/)).toBeVisible()
  await button(page, '次の問題').click()
  await play(page, 'T3')
  await button(page, '次の問題').click()
  await play(page, 'J3')
  await expect(button(page, 'AK')).toBeVisible()
  await expect(button(page, 'J3')).toHaveAttribute('aria-pressed', 'true')
  await button(page, '結果を見る').click()
  await expect(page.getByText('自力正解 2 / 5')).toBeVisible()
  await mobile(page)
  await button(page, 'この3問を復習').click()
  await play(page, '47')
  await expect(page.getByText('自力正解 1 / 3')).toBeVisible()
  await page.reload()
  await expect(page.getByText('3 / 10', { exact: true })).toBeVisible()
  await button(page, '苦手な問題を復習（2問）').click()
  await expect(page.getByRole('group', { name: 'お題の値' })).toHaveText('37')

  const user = 'study' + randomUUID().slice(0, 8)
  await page.goto('/#/user/register')
  await page.getByLabel('表示名', { exact: true }).fill(user)
  await page.getByLabel('ユーザーID', { exact: true }).fill(user)
  await page.getByLabel('メールアドレス', { exact: true }).fill(user + '@example.invalid')
  await page.getByLabel('パスワード', { exact: true }).fill(randomUUID())
  await button(page, '登録する').click()
  await expect(page.locator('header')).toContainText(user)
  await page.goto('/#/stats/book')
  await page.getByLabel('出会い方').selectOption('learn')
  const entries = page.locator('main button.item')
  await expect(entries).toHaveCount(5)
  for (const value of ['47', '57', '73', '103', '113'])
    await expect(entries.getByText(value, { exact: true })).toBeVisible()
  await expect(page.getByRole('progressbar', { name: '2枚以下の素数の達成率' })).toHaveAttribute(
    'value',
    '0',
  )
  await page.getByLabel('出会い方').selectOption({ label: '実戦で出した素数' })
  await expect(entries).toHaveCount(0)
})

test('equivalent products and reversed comparisons use the actual cards', async ({ page }) => {
  requireFeatures('learn')
  await page.setViewportSize({ width: 360, height: 780 })
  await page.goto('/#/learn/recall/factors')
  await play(page, '6=3^2')
  await expect(page.getByText(/右辺は9/)).toBeVisible()
  await play(page, '6=3*2')
  await expect(page.getByText('正解です。')).toBeVisible()
  await button(page, '次の問題').click()
  await play(page, '4=2*2')
  await expect(page.getByText('正解です。')).toBeVisible()
  await button(page, '4 = 2²').click()
  await expect(page.getByRole('region', { name: '出せる手' }).getByRole('img')).toHaveCount(3)
  await mobile(page)
  await page.getByLabel('練習の種類').selectOption('reverse')
  await play(page, '78')
  await expect(page.getByText(/67より小さい数/)).toBeVisible()
  await play(page, '47')
  await expect(page.getByText('正解です。')).toBeVisible()
  await page.getByLabel('練習の種類').selectOption('faces')
  await play(page, 'QK')
  await expect(page.getByText('正解です。')).toBeVisible()
  await mobile(page)
})

test('the drill leads into the chosen course and can run after an offline reload', async ({
  page,
  context,
}) => {
  requireFeatures('learn', 'stats')
  test.skip(process.env.QK_PWA !== '1', 'Service worker requires the production preview')
  await page.goto('/#/learn/drill')
  await page.getByLabel('出題範囲').selectOption({ label: '3枚で偶数を使う' })
  await page.getByRole('link', { name: '手札から出す練習へ' }).click()
  await expect(page).toHaveURL(/#\/learn\/recall\/even$/)
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready
  })
  await context.setOffline(true)
  try {
    await page.reload()
    await expect(page.getByText(/オフラインのため図鑑には記録されません/)).toBeVisible()
    await play(page, '467')
    await expect(page.getByText('正解です。')).toBeVisible()
    await button(page, '647').click()
    await expect(page.getByRole('group', { name: '出す札' }).getByRole('img')).toHaveCount(3)
    await button(page, '次の問題').click()
    await play(page, '24A')
    await expect(page.getByText('自力正解 2 / 5')).toBeVisible()
  } finally {
    await context.setOffline(false)
  }
})

test('large cards and numeric notation fit a narrow screen throughout the exercise', async ({
  page,
}) => {
  requireFeatures('learn')
  await page.addInitScript(() => {
    localStorage.setItem(
      'qk.prefs',
      JSON.stringify({
        theme: 'dark',
        highContrast: true,
        notation: 'numbers',
        textSize: 140,
        cardSize: 140,
      }),
    )
  })
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/#/learn/recall/factors')
  await expect(button(page, '分解する')).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await mobile(page)
  for (let i = 0; i < 10; i++) {
    if (i === 0) await play(page, '6=2*3')
    else await button(page, '答えを見る').click()
    await expect(page.getByRole('region', { name: '出せる手' })).toBeVisible()
    await mobile(page)
    if (i === 6) await expect(button(page, '1・6 = 2⁴')).toHaveAttribute('aria-pressed', 'true')
    if (i === 9) {
      await expect(page.getByText('1313 = 13 × 101', { exact: true })).toBeVisible()
      const row = page.getByRole('group', { name: '出す札' })
      await expect(row.getByRole('img', { name: '13', exact: true })).toHaveCount(3)
      await expect(row.getByRole('img')).toHaveCount(5)
      await expect(page.getByText('手札を使い切れます。')).toBeVisible()
      await expect(page.getByText(/101は10と1で作れます/)).toBeVisible()
    }
    if (i % 5 === 4) {
      await button(page, '結果を見る').click()
      await mobile(page)
      if (i === 4) await button(page, '次の5問').click()
    } else await button(page, '次の問題').click()
  }
})

test('recall question and answer are accessible by keyboard', async ({ page }) => {
  requireFeatures('learn')
  await page.goto('/#/learn/recall')
  await expect(button(page, '出す')).toBeVisible()
  const check = async () => {
    const report = await new AxeBuilder({ page })
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'])
      .analyze()
    expect(report.violations.map((v) => [v.id, v.nodes.map((n) => n.target)])).toEqual([])
  }
  await check()
  await page.keyboard.press('4')
  await page.keyboard.press('7')
  await page.keyboard.press('Enter')
  await expect(button(page, '次の問題')).toBeFocused()
  await check()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: /第2問/ })).toBeFocused()
})
