// Use only a disposable, local QK++ instance. The first seat and a spectator
// stay connected, the second seat leaves the network every other turn.
import { strict as assert } from 'node:assert'
import { setTimeout as delay } from 'node:timers/promises'
import { create, log } from './local-client.mjs'

const turns = Number(process.argv[2] || 4)
const seconds = Number(process.argv[3] || 10)
assert(Number.isInteger(turns) && turns >= 2 && turns <= 30)
assert(Number.isInteger(seconds) && seconds >= 1 && seconds <= 1800)
const players = [await create(), await create()]
const watch = await create(true)
const [a, b] = players
const read = (client, id) => client.request('play.room', { id })
try {
  const { id } = await a.request('play.create')
  const { config } = await read(a, id)
  config.clock = { mode: 'fischer', seconds: seconds * turns + 60, increment: 5 }
  config.first = 0
  config.ranked = true
  await a.request('play.config', { id, config })
  await b.request('play.join', { id })
  await b.request('play.ready', { id, ready: true })
  await a.request('play.start', { id })
  await a.request('play.chat', { id, body: 'よろしく' })
  const start = await read(a, id)
  assert(start.config.ranked)
  let previous = start.timer
  let index = 0
  const epoch = Date.now()
  log('Rated table started, ' + turns + ' turns at ' + seconds + ' second intervals.')
  for (let i = 0; i < turns; i++) {
    const seat = i % 2
    const actor = players[seat]
    const begin = await read(actor, id)
    assert.equal(begin.eventView.turn, seat)
    assert.equal(begin.eventView.revision, index)
    assert.deepEqual(begin.timer, previous)
    await actor.request('play.action', { id, index: index++, action: { type: 'draw' } })
    const drawn = await read(actor, id)
    assert.deepEqual(drawn.timer, previous)
    assert.equal(drawn.eventView.hands[seat].length, 12 + Math.floor(i / 2))
    if (seat === 1) b.disconnect()
    await delay(Math.max(0, epoch + (i + 1) * seconds * 1000 - Date.now()))
    const current = await read(actor, id)
    assert.deepEqual(current.eventView, drawn.eventView)
    assert.deepEqual(current.timer, previous)
    await actor.request('play.action', { id, index: index++, action: { type: 'pass' } })
    const next = await read(a, id)
    assert.equal(next.eventView.turn, 1 - seat)
    assert.equal(
      next.timer.bank[seat],
      previous.bank[seat] - (next.timer.since - previous.since) + 5000,
    )
    assert.equal(next.timer.bank[1 - seat], previous.bank[1 - seat])
    assert.equal(next.timer.deadline, next.timer.since + next.timer.bank[1 - seat])
    previous = next.timer
    const audience = await read(watch, id)
    assert.equal(audience.delay, 0)
    assert.equal(audience.eventView.revision, index)
    assert(audience.eventView.hands.flat().every((c) => c.card === '?' && c.id === null))
    assert.equal(audience.eventView.log[index - 2].text, 'D(?)')
    assert.deepEqual(audience.timer, next.timer)
    assert.equal(audience.chat[0].body, 'よろしく')
    log(
      'Turn ' +
        (i + 1) +
        ' clock, hand and live spectator view verified in ' +
        Math.round((Date.now() - epoch) / 1000) +
        ' s.',
    )
  }
  await a.request('play.leave', { id, expectedPhase: 'playing' })
  const result = await read(watch, id)
  assert(result.view.finished)
  assert.deepEqual(result.view.rank, [1, 0])
  assert(result.result[a.id].delta < 0 && result.result[b.id].delta > 0)
  const review = await watch.request('play.review', { id, index })
  assert.equal(review.view.log.length, index)
  assert(!review.view.hands.flat().includes('?'))
  assert.equal(a.connections, 1)
  assert.equal(watch.connections, 1)
  assert.equal(b.connections, 1 + Math.floor(turns / 2))
  log(
    'Complete. Host and spectator stayed connected. Opponent reconnected ' +
      (b.connections - 1) +
      ' times.',
  )
} finally {
  watch.disconnect()
  for (const player of players) {
    player.disconnect()
    await player.session('delete')
  }
}
