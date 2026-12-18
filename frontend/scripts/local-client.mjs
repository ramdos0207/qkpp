import { strict as assert } from 'node:assert'
import { randomUUID } from 'node:crypto'
import { once } from 'node:events'
import WebSocket from 'ws'

export const log = (message) => console.log(new Date().toISOString(), message)
let seq = 0
export async function create(guest = false, url = process.env.QK_URL || 'http://127.0.0.1:5173') {
  const origin = new URL(url)
  assert(['localhost', '127.0.0.1'].includes(origin.hostname))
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
  const { id } = await session(guest ? 'start' : 'register')
  let socket
  let connections = 0
  async function open() {
    connections++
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
  return {
    id,
    session,
    request,
    disconnect,
    get connections() {
      return connections
    },
  }
}
