// --midnight waits for actual midnight in Japan. --midnight-fast shifts only
// the isolated test server and this tab to 25 seconds before midnight.
import assert from 'node:assert/strict'
import { setTimeout as delay } from 'node:timers/promises'
import { chromium } from '@playwright/test'
import { create, log } from './local-client.mjs'

const day = 86400000
const offset = Number(process.env.QK_TEST_OFFSET_MS || 0)
const until = day - ((Date.now() + offset + 9 * 3600000) % day)
assert(until > 15000, 'Start at least 15 seconds before midnight in Japan')
const target = Date.now() + until + 4000
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH })
const guest = await create(true)
const player = await create()
let registered = false
try {
  const page = await browser.newPage({ locale: 'ja-JP', timezoneId: 'Europe/London' })
  if (offset) await page.clock.install({ time: Date.now() + offset })
  await page.goto(process.env.QK_URL)
  const problem = page.locator('main a[href^="#/learn/puzzles/"]')
  await problem.waitFor()
  const first = await guest.request('learn.catalog')
  assert.equal(await problem.getAttribute('href'), '#/learn/puzzles/' + first.today)
  const old = await player.request('learn.race', { daily: true })
  assert.deepEqual((await guest.request('learn.race', { daily: true })).hand, old.hand)
  await guest.request('math.mark', { number: '101', kind: 'lookup' })
  const previous = await guest.request('stats.book')
  assert.deepEqual(
    previous.entries.map((e) => e.number),
    ['101'],
  )
  guest.disconnect()
  player.disconnect()
  log(
    'Daily deal, guest book and puzzle confirmed. Waiting for midnight in Japan. Offset (ms) ' +
      offset,
  )
  await delay(Math.max(0, target - Date.now()))
  const next = await player.request('learn.catalog')
  assert.notEqual(first.today, next.today)
  assert.equal(await problem.getAttribute('href'), '#/learn/puzzles/' + next.today)
  await assert.rejects(player.request('learn.draw', { daily: true, id: old.id, step: 0 }))
  const race = await guest.request('learn.race', { daily: true })
  assert.notDeepEqual(race.hand, old.hand)
  assert.deepEqual((await player.request('learn.race', { daily: true })).hand, race.hand)
  assert.deepEqual((await guest.request('stats.book')).entries, [])
  await guest.request('math.mark', { number: '103', kind: 'lookup' })
  guest.disconnect()
  const account = await guest.session('register')
  registered = true
  assert.equal(account.id, guest.id)
  const after = await guest.request('stats.book')
  assert.deepEqual(
    after.entries.map((e) => e.number),
    ['103'],
  )
  log(
    'Midnight confirmed. Daily content changed in the live tab. Only today’s guest entries transferred.',
  )
} finally {
  await browser.close()
  guest.disconnect()
  player.disconnect()
  if (registered) await guest.session('delete')
  await player.session('delete')
}
