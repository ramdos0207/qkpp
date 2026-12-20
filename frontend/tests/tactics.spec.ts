import { expect, test } from '@playwright/test'
import { requireFeatures } from './features'

for (const enlarged of [false, true]) {
  test(
    'field tactics keep selection, result and reply denominators distinct' +
      (enlarged ? ' at 140%' : ''),
    async ({ page }) => {
      requireFeatures('stats')
      if (enlarged) {
        await page.addInitScript(() =>
          localStorage.setItem(
            'qk.prefs',
            JSON.stringify({
              textSize: 140,
              cardSize: 140,
              theme: 'dark',
              accent: '#2081b9',
              notation: 'numbers',
            }),
          ),
        )
      }
      const lead = { starter: true, opening: true, firstCards: 6, size: 6 }
      const summary = {
        games: 500,
        wins: 248,
        lists: [[], [], []],
        tactic: { 6: [100, 53, 112, 12] },
        strategy: { long: [122, 60, 144] },
        leads: [
          { ...lead, outcome: 'miss', count: 12, wins: 4 },
          { ...lead, outcome: 'unanswered', count: 23, wins: 16 },
          { ...lead, outcome: 'lost', count: 21, wins: 3 },
          { ...lead, outcome: 'regained', count: 31, wins: 24 },
          { ...lead, outcome: 'other', count: 13, wins: 6 },
          { ...lead, size: 3, firstCards: 3, outcome: 'unanswered', count: 180, wins: 100 },
          { ...lead, size: 4, firstCards: 4, outcome: 'lost', count: 120, wins: 33 },
          { ...lead, starter: false, outcome: 'miss', count: 70, wins: 20 },
          { ...lead, opening: false, outcome: 'other', count: 50, wins: 20 },
        ],
        replySizes: [
          { size: 2, digits: 4, count: 3, answered: 0 },
          { size: 3, digits: 3, count: 49, answered: 34 },
          { size: 3, digits: 4, count: 28, answered: 13 },
          { size: 3, digits: 5, count: 20, answered: 8 },
          { size: 3, digits: 6, count: 3, answered: 0 },
        ],
      }
      await page.routeWebSocket('**/api/ws', (client) => {
        const server = client.connectToServer()
        client.onMessage((frame) => {
          if (typeof frame !== 'string') return server.send(frame)
          const { id, op, data } = JSON.parse(frame)
          if (op === 'stats.numbers') {
            client.send(JSON.stringify({ id, ok: true, data: summary }))
          } else if (op === 'stats.replies') {
            const rows =
              data.size === 2
                ? [{ cards: 'QK', number: '1213', count: 3, answered: 0 }]
                : [
                    { cards: '223', number: '223', count: 49, answered: 34 },
                    { cards: 'JA7', number: '1117', count: 28, answered: 13 },
                    { cards: '2TK', number: '21013', count: 20, answered: 8 },
                    { cards: 'KJK', number: '131113', count: 3, answered: 0 },
                  ]
            const matches = rows.filter(
              (r) => !data.term || r.cards === data.term || r.number === data.term,
            )
            if (data.byValue) matches.reverse()
            client.send(
              JSON.stringify({ id, ok: true, data: { rows: matches, total: matches.length } }),
            )
          } else server.send(frame)
        })
      })
      const widths = [360, 767, 768, 1280]
      async function checkWidths() {
        await page.evaluate(() => document.fonts.ready)
        for (const width of widths) {
          await page.setViewportSize({ width, height: 900 })
          expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
        }
      }
      await page.goto('/#/stats/numbers')
      await page.getByLabel('対局の先手・後手').selectOption({ label: '先手' })
      await page.getByLabel('出すタイミング').selectOption({ label: '初手' })
      const six = page.getByRole('button', { name: /6枚.*25\.0%.*100手/ })
      await six.press('Enter')
      await expect(six).toHaveAttribute('aria-pressed', 'true')
      const panel = page.getByRole('region', { name: '枚数別の結果' })
      await expect(panel).toContainText(/誤宣言\s*12手\s*12\.0%\s*勝ち 4\.0%\s*負け 8\.0%/)
      await expect(panel).toContainText(/返し直して手番を取る\s*31手\s*31\.0%/)
      await checkWidths()
      await page.getByLabel('最初の場の枚数').selectOption({ label: '3枚' })
      await expect(panel).toContainText('180手 ・ 選択率 100.0%')
      await page.getByLabel('対局の先手・後手').selectOption({ label: '後手' })
      await expect(page.getByText(/条件に合う手がありません/)).toBeVisible()
      await page.getByLabel('最初の場の枚数').selectOption({ label: '6枚' })
      await expect(panel).toContainText('70手 ・ 選択率 100.0%')
      await page.getByLabel('対局の先手・後手').selectOption({ label: '先手' })
      await page.getByLabel('出すタイミング').selectOption({ label: '初手以外' })
      await expect(panel).toContainText('50手 ・ 選択率 100.0%')
      await page.getByRole('button', { name: '札のある場に出す' }).press('Enter')
      await page.getByLabel('返しの枚数').selectOption({ label: '3枚' })
      const table = page.getByRole('table', { name: '札の並び別の返し' })
      const row = table.getByRole('row').filter({ hasText: '2TK' })
      await expect(row).toContainText('21013')
      await expect(row).toContainText(/20\.0%\s*20手\s*40\.0%\s*8手/)
      await checkWidths()
      await page.getByLabel('返しの並び順').selectOption({ label: '数が大きい順' })
      await expect(table.locator('tbody tr').first()).toContainText('KJK')
      const search = page.getByRole('searchbox', { name: '札の並びまたは数' })
      await search.fill('2tk')
      await search.press('Enter')
      await expect(table.locator('tbody tr')).toHaveCount(1)
      await expect(row).toContainText('20.0%')
      await page.getByRole('button', { name: '枚数別' }).click()
      await expect(page.getByRole('link', { name: '6枚' })).toHaveAttribute('href', /history\/find/)
      await page.getByRole('button', { name: '戦術別' }).click()
      await expect(page.getByRole('link', { name: '5枚以上の出し方' })).toBeVisible()
      await page.getByRole('button', { name: '空の場に出す' }).click()
      await expect(panel).toContainText('50手 ・ 選択率 100.0%')
    },
  )
}
