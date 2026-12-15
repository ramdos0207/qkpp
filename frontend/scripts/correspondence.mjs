// Real-clock integration check against a throwaway local instance. No permanent
// credentials are required. Each turn is a full hour, including disconnected time.
import { strict as assert } from 'node:assert'
import { randomUUID } from 'node:crypto'
import { setTimeout as delay } from 'node:timers/promises'
import { once } from 'node:events'
import WebSocket from 'ws'

const origin = new URL(process.env.QK_URL || 'http://127.0.0.1:5173')
assert(['localhost', '127.0.0.1'].includes(origin.hostname))
const turns = Number(process.argv[2] || 1)
assert(Number.isInteger(turns) && turns >= 1 && turns <= 24)
const log = (message) => console.log(new Date().toISOString(), message)
let seq = 0
async function create() {
  const handle = 'check' + randomUUID().replaceAll('-', '').slice(0, 10)
  const password = randomUUID()
  const email = handle + '@example.invalid'
  let cookie
  async function session(action) {
    const r = await fetch(new URL('/api/session', origin), {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        Origin: origin.origin,
        ...(cookie ? { Cookie: cookie } : {}),
      },
      body: JSON.stringify({ action, handle, password, email, name: handle }),
    })
    const answer = await r.json()
    assert(answer.ok, answer.error)
    cookie = r.headers.get('set-cookie')?.split(';')[0] || cookie
    return answer.data
  }
  const { id } = await session('register')
  let socket
  async function open() {
    socket = new WebSocket(new URL('/api/ws', origin).href.replace('http:', 'ws:'), {
      headers: { Cookie: cookie, Origin: origin.origin },
      handshakeTimeout: 10000,
    })
    await once(socket, 'open')
    socket.on('error', (e) => log(e.message))
  }
  async function request(op, data = {}) {
    if (socket?.readyState !== WebSocket.OPEN) await open()
    const id = ++seq
    return new Promise((resolve, reject) => {
      function receive(raw) {
        const reply = JSON.parse(raw)
        if (reply.id !== id) return
        clearTimeout(timer)
        socket.off('message', receive)
        if (reply.ok) resolve(reply.data)
        else reject(Error(op + ' ' + reply.error))
      }
      const timer = setTimeout(() => {
        socket.off('message', receive)
        reject(Error('Timeout ' + op))
      }, 15000)
      socket.on('message', receive)
      socket.send(JSON.stringify({ id, op, data }))
    })
  }
  function disconnect() {
    socket?.close()
  }
  return { id, session, request, disconnect }
}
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
  const initial = start.view.hands[0]
  let deadline = start.timer.deadline
  log('Started ' + turns + ' one-hour correspondence turns.')
  for (let n = 0; n < turns; n++) {
    a.disconnect()
    b.disconnect()
    // Check the clock after an actual absence and again after a long-lived connection.
    await delay(Math.max(0, deadline - Date.now() - 30 * 60 * 1000))
    const info = await a.request('play.room', { id })
    assert.equal(info.timer.deadline, deadline)
    assert.deepEqual(info.view.hands[0], initial)
    assert.equal(info.view.log.length, n)
    log('Turn ' + (n + 1) + ': deadline and hand retained after reconnect.')
    if (n % 2 === 0) a.disconnect()
    await delay(Math.max(0, deadline - Date.now() + 3000))
    const next = await b.request('play.room', { id })
    assert.equal(next.view.log.length, n + 1)
    assert.equal(next.view.log.at(-1).action.type, 'timeout')
    assert.equal(next.view.turn, (n + 1) % 2)
    const drift = next.timer.since - deadline
    assert(drift >= 0 && drift < 3000)
    const player = next.view.turn === 0 ? a : b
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
