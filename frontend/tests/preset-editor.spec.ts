import { readFile } from 'node:fs/promises'
import { expect, test, type Page, type Locator } from '@playwright/test'
import { parse } from 'smol-toml'

const button = (scope: Page | Locator, name: string) =>
  scope.getByRole('button', { name, exact: true })
const select = (scope: Page | Locator, name: string) =>
  scope.getByRole('combobox', { name, exact: true })
const field = (scope: Page | Locator, name: string) => scope.getByLabel(name, { exact: true })
async function change(input: Locator, value: string) {
  await input.fill(value)
  await input.blur()
}

async function exported(page: Page) {
  await button(page, 'ファイル').click()
  const download = page.waitForEvent('download')
  await button(page, '一式を書き出す').click()
  const project = JSON.parse(await readFile(await (await download).path(), 'utf8'))
  await page.keyboard.press('Escape')
  return { p: parse(project.toml) as Record<string, any>, sources: project.sources }
}

test('basic options, typed parameters and file IDs round-trip with their bindings', async ({
  page,
}) => {
  await page.goto('/#/rules/compose/standard')
  await change(field(page, '1人あたりの最低枚数'), '12')
  await field(page, '十進数の出し札を図鑑に自己申告する').uncheck()
  await change(field(page, '戦略のファイル名'), 'myBot')
  await select(page, 'botの仮配札で復元する情報').selectOption('classic')
  let { p, sources } = await exported(page)
  expect(p.bot).toEqual({ source: 'myBot', simulation: 'classic' })
  expect(sources.myBot).toContain('export function choose')
  expect(sources.strategy).toBeUndefined()
  expect(p.deck.copies).toEqual({ playersPerCopy: 4, minCardsPerPlayer: 12 })
  expect(p.book).toBeUndefined()
  await select(page, 'botの戦略').selectOption('')
  await select(page, 'botの戦略').selectOption('myBot')
  await field(page, '十進数の出し札を図鑑に自己申告する').check()
  await field(page, 'キー').fill('code')
  await field(page, '初期値').first().fill('007')
  await field(page, '文字列として保存する').check()
  await field(page, '文字列として保存する').blur()
  await field(page, '基本項目のキーと値も編集する').check()
  await button(page, 'openHandsを削除').click()
  await button(page, 'ボタン・表示').click()
  await page.getByRole('button', { name: /^1枚引く/ }).click()
  await select(page, '押したときの関数').selectOption('table/Pass')
  await select(page, '押したときの関数').selectOption('stock/DrawOne')
  await select(page, '表示条件の関数').selectOption('stock/CanDraw')
  await page
    .getByRole('group', { name: '押せる条件の関数', exact: true })
    .getByRole('checkbox')
    .check()
  await select(page, '数譜の関数').selectOption('')
  await field(page, '次の操作と数譜をまとめる').uncheck()
  await button(page, 'イベント').click()
  await page.getByText(/^ルールの配置/).click()
  await change(field(page, 'ルールID').first(), 'table')
  await expect(page.getByRole('alert')).toContainText('使用中')
  await change(field(page, 'ルールID').first(), 'supply')
  await button(page, 'supplyの配置を下へ').click()
  ;({ p, sources } = await exported(page))
  expect(p.rules[1].id).toBe('supply')
  expect(p.events.onStart).toEqual(['supply'])
  expect(p.functions.Draw).toBe('supply')
  expect(sources.supply).toContain('export function Draw')
  expect(sources.stock).toBeUndefined()
  expect(p.params.code).toBe('007')
  expect(p.params.openHands).toBeUndefined()
  expect(p.book.type).toBe('decimal')
  expect(p.bot).toEqual({ source: 'myBot' })
  expect(p.actions[1]).toMatchObject({
    rule: 'supply',
    onClick: 'DrawOne',
    visible: { rule: 'supply', fn: 'CanDraw' },
    enabled: { rule: 'supply', fn: 'CanDraw' },
    joinNext: false,
  })
  expect(p.actions[1].notation).toBeUndefined()
  await button(page, '試し対局を始める').click()
  await expect(button(page, '1枚引く')).toBeEnabled({ timeout: 25000 })
})

test('declarations, repeated fields, options and conditional inputs work without editing TOML', async ({
  page,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      'qk.prefs',
      JSON.stringify({
        textSize: 140,
        cardSize: 140,
        theme: 'dark',
        accent: '#ffbb22',
        fourColor: true,
      }),
    ),
  )
  await page.goto('/#/rules/compose/standard')
  await button(page, 'ボタン・表示').click()
  await page.locator('summary').filter({ hasText: '因数' }).press('Enter')
  const base = page
    .locator('details')
    .filter({ has: page.locator(':scope > summary', { hasText: '底' }) })
  await base.locator('summary').click()
  await select(base, '宣言する札').selectOption('13')
  await change(field(base, '宣言の最小値'), '2')
  await change(field(base, '宣言の最大値'), '10')
  await select(base, '宣言の表示条件').selectOption('numbers/NeedsDeclaration')
  await select(base, '宣言の必須条件').selectOption('false')
  await select(base, '下限の指定').selectOption(':fixed')
  await change(field(base, '最小値'), '2')
  await button(page, '＋ 選択肢').last().click()
  const choice = page.locator('details[open]').filter({ has: select(page, '選択肢の指定') })
  await change(field(choice, '入力名'), 'mode')
  await change(field(choice, '欄のラベル'), '出し方')
  await select(choice, '必須条件').selectOption('true')
  await select(choice, '欄の表示条件').selectOption('stock/CanDraw')
  await change(field(choice, '選択肢の表示名').first(), '通常')
  await change(field(choice, '選択肢の値').last(), '7')
  await button(choice, '選択肢2を上へ').click()
  await button(page, 'mode欄を上へ').click()
  const { p } = await exported(page)
  const fields = p.actions[0].inputs
  expect(fields[1]).toMatchObject({
    name: 'mode',
    label: '出し方',
    required: true,
    options: [7, { value: 0, label: '通常' }],
    visible: { rule: 'stock', fn: 'CanDraw' },
  })
  expect(fields[2].fields[0]).toMatchObject({
    min: 2,
    declaration: {
      rank: 13,
      min: 2,
      max: 10,
      required: false,
      visible: { fn: 'NeedsDeclaration', rule: 'numbers' },
    },
  })
  for (const width of [360, 767, 768, 769, 1280]) {
    await page.setViewportSize({ width, height: 850 })
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
      width,
    )
  }
  await button(page, '試し対局を始める').click()
  await expect(page.getByRole('combobox', { name: '出し方' })).toBeVisible({ timeout: 25000 })
  await page.getByRole('combobox', { name: '出し方' }).selectOption({ label: '通常' })
})

test('group membership, order and IDs stay linked with actions and displays', async ({ page }) => {
  await page.goto('/#/rules/compose/doubt')
  await button(page, 'ボタン・表示').click()
  await page.getByRole('button', { name: /^見送る/ }).click()
  await change(field(page, 'IDを変更'), 'skip')
  await select(page, 'ラベルの指定').selectOption('doubt/ClaimLabel')
  await select(page, '数譜の関数').selectOption('doubt/DoubtNotation')
  await page.getByRole('button', { name: /^次の宣言/ }).click()
  await change(field(page, 'IDを変更'), 'rank')
  await select(page, '表示条件の関数').selectOption('doubt/MyTurn')
  await select(page, '表示する値').selectOption('doubt/Collector')
  await page.getByRole('group', { name: '表示する値', exact: true }).getByRole('checkbox').uncheck()
  await field(page, 'グループID').fill('extra')
  await button(page, 'グループを追加').click()
  await select(page, 'グループの表示条件').selectOption('doubt/IsPlaying')
  await page.getByRole('button', { name: /^＋ 1枚伏せる/ }).click()
  await page.getByRole('button', { name: /^＋ 場札をすべて引き取る/ }).click()
  await button(page, '操作 collectを上へ').click()
  await page.getByRole('button', { name: /^＋ 次の宣言/ }).click()
  await button(page, '上へ').click()
  let { p } = await exported(page)
  expect(p.groups[0].displays).toEqual(['rank'])
  expect(p.groups[1].actions).toEqual(['doubt', 'skip'])
  expect(p.groups[2]).toEqual({
    id: 'extra',
    visible: { rule: 'doubt', fn: 'IsPlaying' },
    actions: ['collect', 'play'],
    displays: ['rank'],
  })
  expect(p.actions[2]).toMatchObject({
    label: { fn: 'ClaimLabel', rule: 'doubt' },
    notation: 'DoubtNotation',
  })
  expect(p.displays[0].value.rule).toBeUndefined()
  expect(p.displays[0]).toMatchObject({ visible: { fn: 'MyTurn' }, value: { fn: 'Collector' } })
  await button(page, '操作 collectを外す').click()
  await button(page, 'グループを削除').click()
  await button(page, '編集を元に戻す').click()
  ;({ p } = await exported(page))
  expect(p.groups[2].actions).toEqual(['play'])
  await button(page, '試し対局を始める').click()
  await expect(button(page, '1枚伏せる')).toBeVisible({ timeout: 25000 })
})

test('new repeated input, function options and player-specific displays compile together', async ({
  page,
}) => {
  await page.goto('/#/rules/compose/empty')
  const controls = button(page, 'ボタン・表示')
  await controls.click()
  await button(page, '＋ 繰り返し').click()
  await change(field(page, '入力名').first(), 'pairs')
  await button(page, '＋ 選択肢').first().click()
  await select(page, '選択肢の指定').selectOption(':new')
  const dialog = page.getByRole('dialog')
  await field(dialog, '関数名').fill('Choices')
  await field(dialog, 'ファイル名').fill('custom')
  await button(dialog, '作成して編集').click()
  await expect(field(page, 'AssemblyScript')).toHaveValue(/Choices\(\): i32\[\]/)
  await controls.click()
  await page.locator('summary').filter({ hasText: 'pairs' }).click()
  await select(page, '下限の指定').selectOption(':new')
  await select(dialog, '作成先').selectOption('custom')
  await button(dialog, '作成して編集').click()
  await expect(field(page, 'AssemblyScript')).toHaveValue(/MinPairs\(\): i32/)
  await controls.click()
  await field(page, '表示ID').fill('points')
  await button(page, '状態表示を追加').click()
  await select(page, '表示位置').selectOption('player')
  await select(page, '表示する値').selectOption(':new')
  await select(dialog, '作成先').selectOption('custom')
  await button(dialog, '作成して編集').click()
  await expect(field(page, 'AssemblyScript')).toHaveValue(/ValuePoints\(player: Player\): string/)
  await change(field(page, 'ファイル名を変更'), 'helpers')
  const { p } = await exported(page)
  expect(p.actions[0].inputs[0]).toMatchObject({
    type: 'repeat',
    name: 'pairs',
    min: { rule: 'helpers', fn: 'MinPairs' },
    fields: [{ type: 'cards' }, { type: 'select', options: { rule: 'helpers', fn: 'Choices' } }],
  })
  expect(p.displays[0].value).toEqual({ rule: 'helpers', fn: 'ValuePoints' })
  await button(page, '試し対局を始める').click()
  await button(page, '繰り返しを追加').click({ timeout: 25000 })
  await expect(select(page, '選択肢').locator('option')).toHaveText(['選択', '0', '1'])
})

test('imported sources can be placed as rules or assigned as the strategy', async ({ page }) => {
  await page.goto('/#/rules/compose/empty')
  await button(page, 'ファイル').click()
  const picker = page.waitForEvent('filechooser')
  await button(page, 'ファイルを読み込む').click()
  await (
    await picker
  ).setFiles([
    {
      name: 'another.ts',
      mimeType: 'text/plain',
      buffer: Buffer.from('export function onTurnStart(): void {}'),
    },
    {
      name: 'otherBot.ts',
      mimeType: 'text/plain',
      buffer: Buffer.from('export function choose(level: i32, seed: i32): i32 { return 0 }'),
    },
  ])
  await select(page, 'botの戦略').selectOption('otherBot')
  await button(page, 'イベント').click()
  await page.getByText(/^ルールの配置/).click()
  await button(page, '＋ another.ts を配置').click()
  await page.getByRole('button', { name: /手番の開始/ }).click()
  await button(page, '＋ another.ts を登録').click()
  const { p } = await exported(page)
  expect(p.events.onTurnStart).toEqual(['another'])
  expect(p.rules.at(-1)).toEqual({ id: 'another', rule: 'another', version: 'v1' })
  expect(p.bot.source).toBe('otherBot')
  page.once('dialog', (dialog) => dialog.accept())
  await button(page, 'anotherの配置を外す').click()
  const after = await exported(page)
  expect(after.p.events.onTurnStart).toEqual([])
  expect(after.sources.another).toContain('onTurnStart')
})

test('numeric cards and custom special numbers survive export and play', async ({ page }) => {
  await page.goto('/#/rules/compose/standard')
  await change(field(page, '配札枚数'), '17')
  await change(field(page, 'グロタンカットの数'), '123')
  await change(field(page, '革命の数'), '593')
  const input = field(page, '札に書く数')
  await input.fill('0593')
  await expect(button(page, '数字札を追加')).toBeDisabled()
  await input.fill('593')
  await input.press('Enter')
  await change(field(page, '593の枚数'), '16')
  await expect(page.getByText('1組 70枚')).toBeVisible()
  for (const width of [360, 767, 768, 1280]) {
    await page.setViewportSize({ width, height: 800 })
    await expect(field(page, '593の枚数')).toBeVisible()
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
      width,
    )
  }
  const { p } = await exported(page)
  expect(p.deck.cards).toEqual({ 593: 16 })
  expect(p.params).toMatchObject({ cutNumber: 123, revolutionNumber: 593 })
  await button(page, '試し対局を始める').click()
  const card = page.locator('.hand').getByRole('img', { name: '593', exact: true }).first()
  await expect(card).toBeVisible({ timeout: 25000 })
  await card.click()
  await button(page, '出す').click()
  const pile = page.locator('section[aria-label="場"]')
  await expect(pile.getByRole('img', { name: '593' })).toHaveCount(1)
  await expect(pile).toContainText('革命中')
})
