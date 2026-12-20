// Run on a disposable local instance. Separately restart the services each
// time the script pauses. Both test accounts are generated in this process.
import { strict as assert } from 'node:assert'
import { createInterface } from 'node:readline/promises'
import { create, log } from './local-client.mjs'

const cli = createInterface({ input: process.stdin, output: process.stdout })
const a = await create(),
  b = await create()
async function pause() {
  a.disconnect()
  b.disconnect()
  await cli.question('Restart the test services, then press Enter. ')
  assert.equal((await a.session('start')).id, a.id)
  assert.equal((await b.session('start')).id, b.id)
}
try {
  await a.request('math.mark', { kind: 'lookup', number: '1213' })
  const book = await a.request('stats.detail', { number: '1213' })
  const { id } = await a.request('play.create')
  const { config } = await a.request('play.room', { id })
  config.first = 0
  config.clock.mode = 'perTurn'
  config.clock.seconds = 600
  await a.request('play.config', { id, config })
  await b.request('play.join', { id })
  await b.request('play.ready', { id, ready: true })
  await a.request('play.start', { id })
  const draw = { id, index: 0, action: { id: 'draw' } }
  await a.request('play.action', draw)
  const before = await a.request('play.room', { id })
  assert.equal(before.eventView.hands[0].length, 12)
  assert(before.timer.deadline > Date.now())
  log('Active table saved.')
  await pause()
  const after = await a.request('play.room', { id })
  assert.deepEqual(after.eventView, before.eventView)
  assert.equal(after.timer.deadline, before.timer.deadline)
  assert.deepEqual(await a.request('stats.detail', { number: '1213' }), book)
  await assert.rejects(a.request('play.action', draw))
  await b.request('play.leave', { id })
  const history = await a.request('stats.history')
  assert.equal(history[0].id, id)
  assert.equal(history[0].rank, 1)
  const review = await a.request('play.review', { id, index: 1 })
  log('Recovered the hand, deadline and book. Stale action rejected. Match saved.')
  await pause()
  assert.deepEqual(await a.request('stats.history'), history)
  assert.deepEqual((await a.request('play.review', { id, index: 1 })).view, review.view)
  assert((await a.request('play.room', { id })).view.finished)
  log('Recovered the result and replay.')
} finally {
  cli.close()
  a.disconnect()
  b.disconnect()
  await a.session('delete')
  await b.session('delete')
}
