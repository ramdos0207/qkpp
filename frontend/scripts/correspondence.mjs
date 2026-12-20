// Real-clock integration check against a throwaway local instance. No permanent
// credentials are required. Each turn is a full hour, including disconnected time.
import { strict as assert } from 'node:assert'
import { setTimeout as delay } from 'node:timers/promises'
import { log, create } from './local-client.mjs'

const turns = Number(process.argv[2] || 1)
assert(Number.isInteger(turns) && turns >= 1 && turns <= 24)
const a = await create(),
  b = await create()
try {
  await a.request('users.follow', { id: b.id, follow: true })
  await b.request('users.follow', { id: a.id, follow: true })
  const { id } = await a.request('play.create', { invite: b.id })
  const { config } = await a.request('play.room', { id })
  assert.equal(config.clock.mode, 'correspondence')
  config.first = 0
  config.clock.seconds = 3600
  await a.request('play.config', { id, config })
  await b.request('play.join', { id })
  await b.request('play.ready', { id, ready: true })
  await a.request('play.start', { id })
  const start = await a.request('play.room', { id })
  const initial = start.eventView.hands[0]
  let deadline = start.timer.deadline
  log('Started ' + turns + ' one-hour correspondence turns.')
  for (let n = 0; n < turns; n++) {
    a.disconnect()
    b.disconnect()
    // Check the clock after an actual absence and again after a long-lived connection.
    await delay(Math.max(0, deadline - Date.now() - 30 * 60 * 1000))
    const info = await a.request('play.room', { id })
    assert.equal(info.timer.deadline, deadline)
    assert.deepEqual(info.eventView.hands[0], initial)
    assert.equal(info.eventView.log.length, n)
    log('Turn ' + (n + 1) + ': deadline and hand retained after reconnect.')
    if (n % 2 === 0) a.disconnect()
    await delay(Math.max(0, deadline - Date.now() + 3000))
    const next = await b.request('play.room', { id })
    assert.equal(next.eventView.log.length, n + 1)
    assert.equal(next.eventView.log.at(-1).text, '% timeout')
    assert.equal(next.eventView.turn, (n + 1) % 2)
    const drift = next.timer.since - deadline
    assert(drift >= 0 && drift < 3000)
    const player = next.eventView.turn === 0 ? a : b
    const notices = await player.request('notices.list')
    assert(notices.some((v) => v.kind === 'async' && v.at >= deadline && v.path === '/room/' + id))
    deadline = next.timer.deadline
    log(
      'Turn ' +
        (n + 1) +
        ': timeout, seat rotation and notification confirmed, drift ' +
        drift +
        ' ms.',
    )
  }
  await a.request('play.leave', { id })
  const { view } = await b.request('play.room', { id })
  assert(view.finished)
  assert.deepEqual(view.rank, [1, 0])
  log('Complete.')
} finally {
  a.disconnect()
  b.disconnect()
  await a.session('delete')
  await b.session('delete')
}
