// Exercise the documented JSON contracts through real HTTP and WebSocket clients.
// The server is always a new process on loopback with a fresh store.
const assert = require('node:assert/strict')
const { execFileSync, spawn } = require('node:child_process')
const { randomUUID } = require('node:crypto')
const { on, once } = require('node:events')
const { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } = require('node:fs')
const { tmpdir } = require('node:os')
const { join, resolve } = require('node:path')
const { test } = require('node:test')
const { setTimeout: wait } = require('node:timers/promises')
const Swagger = require('@apidevtools/swagger-parser')
const Ajv = require('ajv/dist/2020')
const Ws = require('ws')
const { mockAuth } = require('./auth.cjs')

const root = resolve(__dirname, '../..')
const ajv = new Ajv({ strict: false, validateFormats: false, allErrors: true })

function buildServer() {
  // Cargo reports the executable's absolute path even with a custom target dir.
  const output = execFileSync(
    'cargo',
    [
      'build',
      '--locked',
      '-p',
      'qk-server',
      '--features', 'test-auth',
      '--message-format=json-render-diagnostics',
    ],
    { cwd: root, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 },
  )
  for (const line of output.trim().split('\n')) {
    const message = JSON.parse(line)
    if (message.target?.name === 'qk-server' && message.executable)
      return message.executable
  }
  throw new Error('qk-server のビルド結果がありません。')
}

function validate(schema, value, label) {
  const check = ajv.compile(schema)
  // Do not include session cookies, account details or request bodies in errors.
  assert(check(value), label + '  ' + ajv.errorsText(check.errors))
}

test('QK++ HTTP and WebSocket contract', { timeout: 600_000 }, async (t) => {
  const spec = await Swagger.validate(join(root, 'docs/openapi.yaml'), {
    resolve: { external: false },
  })
  const schemas = spec.components.schemas
  const socket = spec.paths['/api/ws'].get['x-websocket']
  const operations = socket.operations
  assert.deepEqual(
    Object.keys(operations).sort(),
    [...schemas.ClientMessage.properties.op.enum].sort(),
  )
  for (const schema of Object.values(schemas)) ajv.compile(schema)
  for (const op of Object.values(operations)) {
    ajv.compile(op.request)
    ajv.compile(op.result)
  }
  // The server unit test fills the queue deterministically. Validate the wire
  // contract here without depending on the speed of concurrent bot searches.
  const busy = { id: 7, ok: false, code: 'compute_busy', error: '計算が混み合っています。' }
  validate(socket.response, busy, 'compute admission failure')
  assert.equal(ajv.compile(socket.response)({ ...busy, code: 'unknown' }), false)
  const built = buildServer()
  const dir = mkdtempSync(join(tmpdir(), 'qk-contract-'))
  // Concurrent Cargo builds may replace the executable between restarts.
  const binary = join(dir, 'qk-server')
  copyFileSync(built, binary)
  const mock = await mockAuth()
  writeFileSync(join(dir, '.env'), Object.entries(mock.env)
    .filter(([key]) => key !== 'QK_TEST_AUTH_PORT')
    .map(([key, value]) => key + '=' + JSON.stringify(value)).join('\n'), { mode: 0o600 })
  const { listen } = await import('../../rules/compiler/server.mjs')
  const compilerPath = join(dir, 'compiler.sock')
  let compiler = await listen(compilerPath)
  const done = new Set()
  const live = new Set()
  const storage = { QK_DATA: join(dir, 'db.json') }
  let postgres
  let processHandle,
    origin,
    seq = 0

  async function startServer(admin = '') {
    // Intentionally exclude DATABASE_URL and every other parent environment
    // variable. Reuse the temporary store only across this test's own restart.
    processHandle = spawn(binary, [], {
      cwd: dir,
      env: {
        QK_BIND: '127.0.0.1:' + mock.port,
        QK_TEST_AUTH_PORT: mock.env.QK_TEST_AUTH_PORT,
        ...storage,
        QK_COMPILER_SOCKET: compilerPath,
        QK_ADMIN_ID: admin,
      },
      stdio: ['ignore', 'pipe', 'inherit'],
    })
    const [first] = await Promise.race([
      once(processHandle.stdout, 'data', {
        signal: AbortSignal.timeout(10_000),
      }),
      once(processHandle, 'exit').then(() => {
        throw new Error('サーバーを起動できません。')
      }),
    ])
    const addr = first
      .toString()
      .match(/QK\+\+ listening on (127\.0\.0\.1:\d+)/)
    assert(addr, 'ローカルサーバーのポートを確認できません。')
    origin = 'http://' + addr[1]
  }
  async function stopServer() {
    for (const ws of live) ws.terminate()
    live.clear()
    if (
      processHandle &&
      processHandle.exitCode === null &&
      processHandle.signalCode === null
    ) {
      const exited = once(processHandle, 'exit')
      processHandle.kill()
      await exited
    }
  }
  t.after(async () => {
    await stopServer()
    await mock.close()
    await new Promise((resolve) => compiler.close(resolve))
    if (postgres) execFileSync('docker', ['stop', postgres])
    rmSync(dir, { recursive: true, force: true })
  })

  // Use a new, network-isolated cluster. Never accept an external DB URL.
  if (process.env.QK_CONTRACT_POSTGRES === '1') {
    const socket = join(dir, 'pg')
    mkdirSync(socket)
    postgres = execFileSync('docker', [
      'run', '--rm', '--detach', '--network', 'none',
      '--tmpfs', '/var/lib/postgresql/data',
      '--mount', `type=bind,source=${socket},target=/var/run/postgresql`,
      '-e', 'POSTGRES_HOST_AUTH_METHOD=trust', 'postgres:16',
      '-c', 'listen_addresses=',
    ], { encoding: 'utf8' }).trim()
    for (let i = 0; i < 100; i++) {
      const logs = execFileSync('docker', ['logs', postgres], {
        encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'],
      })
      if (logs.includes('init process complete')) break
      await wait(150)
    }
    execFileSync('docker', ['exec', postgres, 'pg_isready', '-U', 'postgres'])
    execFileSync('cargo', [
      'test', '--locked', '-p', 'qk-server',
      'storage::tests::postgres_schema_roundtrip_and_rollback',
      '--', '--ignored', '--exact',
    ], {
      cwd: root,
      env: { ...process.env, QK_TEST_POSTGRES_SOCKET: socket },
      stdio: 'inherit',
    })
    storage.DATABASE_URL = `host='${socket}' user=postgres dbname=postgres`
  }

  async function post(path, data, cookie = '', success = true) {
    const shape = spec.paths[path.startsWith('/api/auth/') ? '/api/auth/{provider}' : path].post
    validate(
      shape.requestBody.content['application/json'].schema,
      data,
      path + ' request',
    )
    const result = await fetch(origin + path, {
      method: 'POST',
      headers: { origin, 'Content-Type': 'application/json', cookie },
      body: JSON.stringify(data),
      redirect: 'error',
      signal: AbortSignal.timeout(20_000),
    })
    assert.equal(result.status, 200, path)
    const body = await result.json()
    validate(
      shape.responses['200'].content['application/json'].schema,
      body,
      path + ' result',
    )
    assert.equal(body.ok, success, path + ' ' + (body.error || ''))
    return {
      cookie: result.headers.get('set-cookie')?.split(';')[0] || cookie,
      me: body.data,
      error: body.error,
    }
  }

  async function connect(cookie) {
    const ws = new Ws(origin.replace('http://', 'ws://') + '/api/ws', {
      headers: { origin, cookie },
      handshakeTimeout: 10_000,
    })
    live.add(ws)
    ws.once('close', () => live.delete(ws))
    const messages = on(ws, 'message', { close: ['close'], signal: t.signal })
    await once(ws, 'open')
    async function call(op, data = {}, success = true, invalid = false) {
      // The real server enforces a 60 messages per second limit on each socket.
      await wait(20)
      const request = { id: ++seq, op, data }
      const schema = operations[op]
      assert(schema, '未定義の操作 ' + op)
      validate(socket.request, request, 'WebSocket request')
      if (invalid) assert.equal(ajv.compile(schema.request)(data), false, op + ' should be invalid')
      else validate(schema.request, data, op + ' request')
      ws.send(JSON.stringify(request))
      const timeout = setTimeout(() => ws.terminate(), 20_000)
      try {
        while (true) {
          const next = await messages.next()
          assert(!next.done, op + ' の応答前に切断されました。')
          const body = JSON.parse(next.value[0].toString())
          validate(socket.response, body, 'WebSocket message')
          if (body.changed) {
            if (body.play) call.activity = body.play
            continue
          }
          assert.equal(body.id, request.id, op)
          assert.equal(body.code, undefined, op + ' must not report a pre-execution rejection')
          assert.equal(body.ok, success, op + ' ' + (body.error || ''))
          if (success) {
            validate(schema.result, body.data, op + ' result')
            done.add(op)
          }
          return body.data
        }
      } finally {
        clearTimeout(timeout)
      }
    }
    call.invalid = (op, data) => call(op, data, false, true)
    call.close = async () => {
      const closed = once(ws, 'close')
      ws.close()
      await closed
    }
    return call
  }

  await startServer()
  const healthResponse = await fetch(origin + '/api/health', {
    redirect: 'error',
    signal: AbortSignal.timeout(10_000),
  })
  assert.equal(healthResponse.status, 200)
  const health = await healthResponse.json()
  validate(
    spec.paths['/api/health'].get.responses['200'].content['application/json']
      .schema,
    health,
    'health',
  )
  assert.equal((await fetch(origin + '/api/math', { method: 'POST' })).status, 404)
  const auth = (data, cookie) => post('/api/session', data, cookie)
  const start = await auth({ action: 'start' })
  const guest = await connect(start.cookie)
  await t.test('guest room limits span tabs and creation operations', async () => {
    const cookie = (await auth({ action: 'start' })).cookie
    const a = await connect(cookie), b = await connect(cookie)
    const first = await a('play.create')
    const second = await b('play.create')
    await a('play.create', {}, false)
    const solo = await b('play.solo', { level: 1 })
    await a('play.solo', { level: 1 }, false)
    await b('play.leave', first)
    await a('play.leave', solo)
    // Room capacity is available again, but the sixth request must wait.
    await b('play.create', {}, false)
    await a('play.leave', second)
    await Promise.all([a.close(), b.close()])
  })
  await guest('admin.seed', {}, false)
  await guest('admin.seedStatus', {}, false)
  await guest('guest.name', { name: '例' })
  const iconRgba = Buffer.alloc(128 * 128 * 4, 255).toString('base64')
  await guest('users.edit', { name: '例', iconRgba }, false)
  await t.test('guest feedback is private and accepts multiple lines', async () => {
    await guest('feedback.list', {}, false)
    await guest('feedback.add', { message: '  \n  ' }, false)
    await guest.invalid('feedback.add', { message: '数'.repeat(2001) })
    await guest('feedback.add', { message: '  使い方\nここを改善してほしい  ' })
  })
  // A trial belongs to one socket, even for guests and tabs with the same cookie.
  const trial = (client, slot, command, ok = true) =>
    client('trial.run', { slot, command }, ok)
  await t.test('guest analysis is isolated by connection and slot', async () => {
    const deal = { op: 'start', players: 2, first: 0, seed: 57, settings: {} }
    const opening = await trial(guest, 1, deal)
    assert.notEqual(opening.view.hands[0][0], '?')
    assert.equal(opening.view.hands[1][0], '?')
    const spectate = { op: 'spectate' }
    const spectator = await trial(guest, 1, spectate)
    assert(spectator.hands.flat().every((card) => card === '?'))
    assert(!('deck' in spectator))
    const tab = await connect(start.cookie)
    await trial(tab, 1, { op: 'analyze' }, false)
    await trial(tab, 1, { ...deal, first: 1 })
    const draw = { op: 'action', index: 0, action: { type: 'draw' } }
    await trial(guest, 1, draw)
    await trial(guest, 1, draw, false)
    assert.equal((await trial(guest, 1, spectate)).log.length, 1)
    assert.equal((await trial(tab, 1, spectate)).log.length, 0)
    await tab.close()
    const position = {
      op: 'position', hands: [['5', '7', '3'], ['K']], deck: [], turn: 0,
      settings: {}, revolution: false, seed: 57,
    }
    await trial(guest, 2, position)
    await guest.invalid('trial.run', {
      slot: 2, command: { ...position, settings: { presetVersion: 'v2' } },
    })
    for (const type of ['give', 'discard']) {
      await guest.invalid('trial.run', {
        slot: 2, command: { op: 'action', index: 0, action: { type, cards: ['5'] } },
      })
    }
    const play = { type: 'play', cards: ['5', '7'] }
    const probes = await trial(guest, 2, {
      op: 'probe', index: 0, actions: [play, { type: 'play', cards: ['2'] }],
    })
    assert(probes[0].move.clear && probes[1].rejected)
    assert.deepEqual((await trial(guest, 2, { op: 'analyze' })).view.hands, position.hands)
    await trial(guest, 2, { op: 'action', index: 0, action: play })
    await trial(guest, 2, { op: 'inspectPlay', index: 0 })
    await trial(guest, 2, { op: 'seek', index: 0 })
    await trial(guest, 2, { op: 'replay', index: 0, actions: [play, play] }, false)
    assert.equal((await trial(guest, 2, spectate)).log.length, 0)
    await trial(guest, 2, { op: 'replay', index: 0, actions: [play] })
    await trial(guest, 2, { op: 'hints' })
    await trial(guest, 2, { op: 'auto', count: 1, level: 2 })
    const emptyCpu = { ...position, hands: [position.hands[0], []] }
    await trial(guest, 2, emptyCpu, false)
    await trial(guest, 2, { ...emptyCpu, noCpuTurn: true })
    const handoff = await trial(guest, 2, { op: 'action', index: 0, action: { type: 'pass' } })
    assert.equal(handoff.view.finished, true)
    assert.deepEqual(handoff.view.rank, [1, 0])
    assert.deepEqual((await trial(guest, 2, { op: 'analyze' })).view.rank, handoff.view.rank)
    await trial(guest, 2, {
      op: 'compare', settings: {}, players: 2, trace: true,
      samples: [{ action: play, hand: 3, remaining: 0, revolution: false, drew: false }],
    })
    await trial(guest, 2, { ...position, hands: [['2', '5', '6', '2', '2', '3'], ['K']] })
    const equation = {
      type: 'play', cards: ['2', '5', '6'], jokers: [],
      factors: [{ cards: ['2'], exponent: ['2'], tower: [['3']] }],
    }
    const result = await trial(guest, 2, { op: 'action', index: 0, action: equation })
    assert.deepEqual(result.view.log[0].action, equation)
    assert.equal(result.view.log[0].text, '256=2^2^3#')
    await trial(guest, 2, { ...position, hands: [['X', 'X', 'X'], ['K']] })
    const solo = { type: 'play', cards: ['X'] }
    await trial(guest, 2, { op: 'action', index: 0, action: solo })
    const warning = await trial(guest, 2, { op: 'action', index: 1, action: solo })
    assert.equal(warning.view.singleJokers, 2)
    const loss = await trial(guest, 2, { op: 'action', index: 2, action: solo })
    assert.deepEqual(loss.view.rank, [1, 0])
    assert.equal(loss.view.log[2].disqualified, true)
    assert.equal(loss.view.log[2].out, false)
    await trial(guest, 3, deal)
    await trial(guest, 4, deal)
    await trial(guest, 5, deal, false)
    await guest('trial.close', { slot: 2 })
    await trial(guest, 2, spectate, false)
    await trial(guest, 5, deal)
    assert.deepEqual(await trial(guest, 1, { op: 'seek', index: 0 }), { ...opening, length: 1 })
    await guest.close()
    const reconnected = await connect(start.cookie)
    await trial(reconnected, 1, spectate, false)
    await reconnected.close()
  })
  const account = async (handle, cookie) => {
    const email = handle + '@example.invalid',
      password = randomUUID()
    cookie ||= (await auth({ action: 'start' })).cookie
    await post('/api/mail', { action: 'verify', email }, cookie)
    const code = mock.code(email)
    assert(code)
    const who = await auth(
      { action: 'register', email, password, name: handle, handle, code },
      cookie,
    )
    return { ...who, email, password }
  }
  const host = await account('first1', start.cookie),
    other = await account('other1')
  const googlePath = '/api/auth/google'
  const iconPath = '/api/icons/{uid}/{version}'
  async function authorize(cookie, action = 'login', path = googlePath, password) {
    const { me } = await post(path, { action, password, prefs: { theme: 'dark' } }, cookie)
    assert.equal(new URL(me.url).origin, mock.issuer)
    const consent = await fetch(me.url, { redirect: 'manual' })
    const target = new URL(consent.headers.get('location'))
    assert.equal(target.origin + target.pathname, origin + path + '/callback')
    return target
  }
  async function callback(cookie, target, location = '/#/user/login/auth-error') {
    const response = await fetch(target, { redirect: 'manual', headers: { cookie } })
    const headers = spec.paths['/api/auth/{provider}/callback'].get.responses['303'].headers
    assert.equal(response.status, 303)
    assert.equal(response.headers.get('cache-control'), 'no-store')
    validate(headers.Location.schema, response.headers.get('location'), 'OAuth redirect')
    assert.equal(response.headers.get('location'), location)
    const session = response.headers.get('set-cookie')
    if (location.endsWith('auth-error')) {
      assert(!session)
      return
    }
    validate(headers['Set-Cookie'].schema, session, 'OAuth session cookie')
    assert(session.includes('HttpOnly') && session.includes('SameSite=Lax'))
    const rotated = session.split(';')[0]
    assert(rotated !== cookie)
    return auth({ action: 'start' }, rotated)
  }
  const before = await auth({ action: 'start' })
  await t.test('Google binds the callback to one browser and verifies the ID token', async () => {
    await post(googlePath, { action: 'login' }, host.cookie, false)
    await post(googlePath, { action: 'delete' }, before.cookie, false)
    mock.cancel = true
    const denied = await authorize(before.cookie)
    await callback(before.cookie, denied)
    mock.cancel = false
    const target = await authorize(before.cookie)
    await callback(other.cookie, target)
    const changed = new URL(target)
    changed.searchParams.set('state', randomUUID())
    await callback(before.cookie, changed)
    assert.equal(mock.exchanges, 0)
    mock.invalidSignature = true
    await callback(before.cookie, target)
    mock.invalidSignature = false
    await callback(before.cookie, target)
    assert.equal(mock.exchanges, 1)
    for (const [key, value] of Object.entries({ nonce: 'wrong', iss: 'wrong', aud: 'wrong', exp: 1 })) {
      mock.claims[key] = value
      await callback(before.cookie, await authorize(before.cookie))
      delete mock.claims[key]
    }
    assert.equal((await auth({ action: 'start' }, before.cookie)).me.guest, true)
    await post('/api/session', {
      action: 'register', name: 'Missing', handle: 'missing', email: 'missing@example.invalid', password: randomUUID(),
    }, before.cookie, false)
  })
  let member
  async function playThree(client) {
    const room = await client('play.solo', {
      level: 1, settings: { handSize: 1, deck: '2*3', jokers: 0 },
    })
    const { eventView } = await client('play.room', room)
    await client('play.action', {
      ...room, index: 0, action: { id: 'play', cards: { cards: [eventView.hands[0][0].id] } },
    })
    return (await client('play.room', room)).result
  }
  await t.test('Google upgrades a guest without publishing private identity data', async () => {
    const client = await connect(before.cookie)
    await client('math.mark', { kind: 'lookup', number: '47' })
    assert.deepEqual((await playThree(client))[before.me.id].achievements, [])
    await client.close()
    mock.claims.email = host.email
    mock.claims.email_verified = true
    member = await callback(before.cookie, await authorize(before.cookie), '/#/')
    assert.equal(member.me.id, before.me.id)
    assert.equal(member.me.guest, false)
    assert.deepEqual(member.me.providers, ['google'])
    assert.equal(member.me.name, member.me.handle)
    assert.notEqual(member.me.id, host.me.id)
    delete mock.claims.email
    delete mock.claims.email_verified
    assert.match(member.me.handle, /^qk[a-f0-9]{12}$/)
    assert.equal(member.me.email, '')
    assert.equal(member.me.prefs.theme, 'dark')
    assert(!JSON.stringify(member.me).includes(mock.claims.sub))
    assert.notEqual((await auth({ action: 'start' }, before.cookie)).me.id, member.me.id)
    await post('/api/auth/x', { action: 'link' }, member.cookie, false)
    const password = randomUUID()
    await post('/api/session', { action: 'change', email: 'new@example.invalid', password }, member.cookie, false)
    await post('/api/session', { action: 'delete', password }, member.cookie, false)
    member = await callback(member.cookie, await authorize(member.cookie, 'confirm'), '/#/user/settings')
    await post('/api/session', { action: 'unlink', provider: 'google' }, member.cookie, false)
  })
  const first = await connect(host.cookie),
    second = await connect(other.cookie)
  async function getIcon(url, status = 200, cookie = other.cookie) {
    const shape = spec.paths[iconPath].get
    validate(schemas.IconUrl, url, 'icon URL')
    const response = await fetch(origin + url, { headers: { cookie, origin } })
    assert.equal(response.status, status)
    assert(shape.responses[status])
    if (status !== 200) return
    assert(Object.hasOwn(shape.responses[200].content, response.headers.get('content-type')))
    const png = Buffer.from(await response.arrayBuffer())
    assert.equal(png.subarray(0, 8).toString('hex'), '89504e470d0a1a0a')
    assert.equal(png.readUInt32BE(16), 128)
    assert.equal(png.readUInt32BE(20), 128)
  }
  const profileEdit = { name: host.me.name, icon: 'Q' }
  await first('users.edit', { ...profileEdit, iconRgba })
  const iconUrl = (await first('me')).iconUrl
  await t.test('only pixels are accepted and the current icon is shared with other sessions', async () => {
    await getIcon(iconUrl)
    await getIcon(iconUrl, 401, '')
    await first.invalid('users.edit', { ...profileEdit, iconRgba: 'data:image/svg+xml,<svg/>' })
    await first.invalid('users.edit', { ...profileEdit, iconRgba: 'x'.repeat(87384) })
    assert.equal((await second('users.profile', { handle: host.me.handle })).iconUrl, iconUrl)
    assert.equal((await second('users.search', { q: host.me.handle }))[0].iconUrl, iconUrl)
    assert.equal((await second('me')).iconUrl, undefined)
  })
  await second('feedback.add', { message: '登録者からの感想' })
  await second('feedback.list', {}, false)
  const source = (file) => require('node:fs').readFileSync(join(root, file), 'utf8')
  const project = {
    toml: source('rules/presets/doubt/preset.toml'),
    sources: {
      doubt: source('rules/presets/doubt/doubt.ts'),
    },
  }
  const build = await first('rules.build', { project })
  const reference = await first('rules.build', { project: { bot: source('rules/bots/strategies/doubt.ts') } })
  await t.test('only server-built modules are accepted, with owner and type checks', async () => {
    assert.deepEqual(await first('rules.build', { project }), build)
    await second('play.create', build, false)
    await second('rules.save', { name: 'copy', ...build }, false)
    await trial(second, 1, { op: 'events.start', ...build }, false)
    await first('play.create', reference, false)
    await first('rules.build', { project: { bot: 'export function choose():i32{return 0}' } }, false)
    await first('rules.build', { project: { bot: ' '.repeat(96 * 1024) + 'x' } }, false)
    await first('rules.build', { project: { bot: 'import {load} from "../bots/sdk"\nexport function choose(l:i32,s:i32):i32{return 0}' } }, false)
    await first.invalid('rules.build', { project: { ...project, wasm: 'AA==' } })
    await first.invalid('rules.save', { name: 'swap', project, ...reference })
    const bundle = JSON.parse(source('rules/events.json')).doubt
    await first.invalid('play.create', { ...build, eventBundle: bundle })
    await first.invalid('trial.run', { slot: 1, command: { op: 'events.start', bundle } })
    await first.invalid('trial.run', { slot: 1, command: {
      op: 'events.reference', ...reference, wasm: 'AA==',
    } })
  })
  const pinned = await first('rules.save', { name: 'pinned', ...build })
  await t.test('compiled rule trials mask hands and support undo', async () => {
    await trial(first, 1, { op: 'events.validate', ...build })
    await trial(first, 1, { op: 'events.start', ...build, botBuildId: build.buildId }, false)
    const preview = await trial(first, 1, { op: 'events.start', ...build, botBuildId: reference.buildId, players: 3 })
    assert.equal(preview.fuel.limit, 16000000)
    assert.equal(preview.fuel.callbackLimit, 3000000)
    assert.equal(preview.fuel.bot, null)
    assert(preview.fuel.rule.used >= preview.fuel.rule.peak && preview.fuel.rule.peak > 0)
    assert.match(preview.fuel.rule.callback, /onStart/)
    const observe = { op: 'events.view', viewer: -1 }
    await trial(second, 1, observe, false)
    const masked = await trial(first, 1, observe)
    assert.deepEqual(masked.fuel.rule, preview.fuel.rule)
    assert(masked.hands.flat().every((c) => c.card === '?' && c.id == null))
    assert(masked.deck.every((c) => c === '?'))
    assert.equal(masked.actions.length, 0)
    const move = {
      op: 'events.act', revision: 0, input: { id: 'play', cards: { cards: [preview.hands[0][0].id] } },
    }
    const moved = await trial(first, 1, move)
    assert.equal(moved.field[0].cards[0], '?')
    assert.equal(moved.fuel.bot, null)
    assert(moved.fuel.rule.used > 0)
    const estimate = { op: 'events.estimates', revision: 1, level: 1 }
    await trial(first, 1, { ...estimate, revision: 0 }, false)
    const rates = await trial(first, 1, estimate)
    assert.equal(rates.from, 0)
    assert.deepEqual(rates.history.map((row) => row.length), [3, 3])
    assert.match(rates.estimate, /bot対局[1-9]/)
    assert.deepEqual(await trial(first, 1, estimate), rates)
    await trial(first, 1, move, false)
    const undone = await trial(first, 1, { op: 'events.undo' })
    assert.equal(undone.revision, 0)
    assert.deepEqual(undone.fuel, preview.fuel)
    const redone = await trial(first, 1, { op: 'events.redo' })
    assert.equal(redone.revision, 1)
    assert.deepEqual(redone.fuel, moved.fuel)
    await trial(first, 1, { op: 'events.reference', ...reference })
    await trial(first, 1, { op: 'events.undo' })
    const botMove = await trial(first, 1, { op: 'events.bot', reference: true, revision: 0 })
    assert.equal(botMove.fuel.bot.limit, 24000000)
    assert.equal(botMove.fuel.bot.initLimit, 2000000)
    assert(botMove.fuel.bot.used > 0 && botMove.fuel.bot.used <= botMove.fuel.bot.limit)
    assert.deepEqual((await trial(first, 1, observe)).fuel.bot, botMove.fuel.bot)
    const deal = await trial(first, 1, { op: 'events.restart', batch: true, seed: 57 })
    assert.deepEqual(deal, { turn: 0, revision: 0, ranks: [] })
    const played = await trial(first, 1, {
      op: 'events.bot', reference: true, botsOnly: true, level: 3, revision: 0, batch: true,
    })
    assert.equal(played.revision, 1)
    await first('trial.close', { slot: 1 })
  })
  const eventRoom = await first('play.create', {
    ...build,
    access: 'public',
    clock: { mode: 'none', seconds: 0, increment: 0 },
  })
  // Every preset accepts bots.
  const botRoom = await first('play.create', { ...build, access: 'private' })
  await first('play.bot', { ...botRoom, level: 1 })
  await first('play.bot', { ...botRoom, level: 2, policy: 'auto' })
  const withBot = await first('play.room', botRoom)
  assert.equal(withBot.custom, true)
  assert.equal(withBot.players[1].level, 1)
  await first('play.leave', botRoom)
  assert.equal(withBot.players[1].botKind, 'auto')
  assert.equal(withBot.players[2].botKind, 'auto')
  assert(!JSON.stringify(withBot).includes('"botWasm"'))
  const bot = `import {json, submit, kind, count} from "./sdk"
    export function choose(level:i32, seed:i32):i32 {
      if (!json().includes('"hands"')) return -1
      for (let i = 0; i < count(); i++) if (kind(i) == 3) return submit(json(i))
      return -1
    }`
  const strategy = await first('rules.build', { project: { bot } })
  await first('rules.save', { name: 'bot', botTarget: strategy.buildId, ...strategy }, false)
  const work = await first('rules.save', { name: 'bot', botTarget: 'standard', ...strategy })
  const otherBot = await first('rules.save', { name: 'bot2', botTarget: 'standard', botLevel: 4, ...strategy })
  const forDoubt = await first('rules.save', { name: 'doubt-bot', botTarget: pinned.id, ...reference })
  const custom = await second('play.create', { buildId: pinned.id })
  assert.equal((await second('play.room', custom)).config.ranked, false)
  await second('play.saveTemplate', { ...custom, name: 'rules only' })
  const [ruleSnapshot] = await second('play.templates')
  const reuse = await second('play.create')
  await first('play.join', reuse)
  const select = { config: { settings: ruleSnapshot.config.settings }, ruleTemplate: ruleSnapshot.id }
  await first('play.config', { ...eventRoom, ...select }, false)
  await second('play.config', { ...reuse, ...select, keepPreset: true }, false)
  await second('play.config', { ...reuse, ...select, buildId: pinned.id }, false)
  await second('play.config', { ...reuse, ...select })
  const applied = await second('play.room', reuse)
  assert.deepEqual(applied.eventPreset, ruleSnapshot.eventBundle.preset)
  assert.equal(applied.botTarget, pinned.id)
  assert.equal(applied.players.length, 2)
  await first('play.leave', reuse)
  await second('play.leave', reuse)
  const eventTemplate = {
    ...select, name: 'Template league', mode: 'league', preset: 'standard', start: Date.now(),
  }
  await first('events.create', eventTemplate, false)
  const templateLeague = await second('events.create', eventTemplate)
  await second('play.deleteTemplate', { template: ruleSnapshot.id })
  await second('play.bot', { ...custom, policy: { buildId: work.id } }, false)
  await second('play.bot', { ...custom, policy: { buildId: forDoubt.id } })
  await second('play.leave', custom)
  const mixed = await second('play.create')
  await second('play.config', { ...mixed, config: { ranked: false } })
  await second('play.bot', { ...mixed, policy: { official: 'easy' } })
  await second('play.bot', { ...mixed, policy: { buildId: work.id } })
  await second('play.bot', { ...mixed, policy: { buildId: otherBot.id }, level: 1 }, false)
  await second('play.bot', { ...mixed, policy: { buildId: otherBot.id } })
  const lineup = await second('play.room', mixed)
  assert.deepEqual(lineup.players.slice(1).map(p => p.botId), ['easy', work.id, otherBot.id])
  assert.equal(lineup.players[3].level, 4)
  assert.equal(lineup.players[1].botRating, 1500)
  assert.equal(lineup.players[2].botRating, undefined)
  assert.match(lineup.players[2].name, /first1/)
  await second('play.config', { ...mixed, config: { ranked: true } }, false)
  await second('play.config', { ...mixed, config: { settings: { preset: 'classic' } } }, false)
  await second('play.saveTemplate', { ...mixed, name: 'mixed' })
  const swapBot = { ...mixed, seat: 1, setupRevision: lineup.setupRevision, policy: { buildId: work.id } }
  await second('play.bot', swapBot)
  await second('play.bot', swapBot, false)
  const swapped = await second('play.room', mixed)
  assert.equal(swapped.players[1].botId, work.id)
  assert.notEqual(swapped.players[1].uid, swapped.players[2].uid)
  assert.equal(swapped.players[3].botId, otherBot.id)
  await second('play.leave', mixed)
  assert.equal((await second('rules.list')).find(r => r.id === work.id).format, 'bot')
  assert.deepEqual((await second('rules.get', work)).project, { bot })
  const changed = await first('rules.save', {
    name: 'bot', botTarget: 'standard', botLevel: 5, previous: work.id, ...strategy,
  })
  assert.notEqual(changed.id, work.id)
  assert.equal((await second('rules.get', work)).botLevel, 3)
  const quick = await second('play.solo', { policy: { buildId: changed.id } })
  const quickView = await second('play.room', quick)
  assert.equal(quickView.official, true)
  assert.equal(quickView.config.ranked, false)
  assert.equal(quickView.players[1].level, 5)
  assert.equal(quickView.players[1].botVersion, 2)
  await second('play.leave', quick)
  await first('rules.delete', changed)
  await second('play.solo', { policy: { buildId: work.id } }, false)
  const mine = await first('play.create')
  await first('play.bot', { ...mine, level: 3 })
  const officialGame = await first('play.room', mine)
  assert.equal(officialGame.config.ranked, true)
  assert.equal(officialGame.players[1].botKind, 'official')
  await first('play.remove', { ...mine, seat: 1 })
  await first('play.config', { ...mine, config: { ranked: false } })
  await first.invalid('play.bot', { ...mine, level: 2, policy: { custom: 'AA==' } })
  await first('play.bot', { ...mine, level: 2, policy: build }, false)
  await first('play.bot', { ...mine, level: 2, policy: strategy })
  const customSeat = await first('play.room', mine)
  assert.equal(customSeat.players[1].botKind, 'custom')
  assert(!JSON.stringify(customSeat).includes('"custom":{'))
  assert(!JSON.stringify(customSeat).includes(bot))
  await first('play.config', { ...mine, config: { ranked: true } }, false)
  assert.equal((await fetch(origin + '/api/bot', { method: 'POST' })).status, 404)
  await second('play.join', eventRoom)
  await second('play.ready', { ...eventRoom, ready: true })
  await first('play.start', eventRoom)
  const acting = (await first('play.room', eventRoom)).eventView.turn
  const play = acting ? second : first
  const hand = (await play('play.room', eventRoom)).eventView.hands[acting]
  const eventAction = {
    ...eventRoom,
    index: 0,
    action: { id: 'play', cards: { cards: [hand[0].id] } },
  }
  await play('play.action', eventAction)
  await first('play.room', { ...eventRoom, replayIndex: 0 }, false)
  await first('play.estimates', eventRoom, false)
  await first.close()
  await second.close()
  // Seed a previously suspended account in the isolated store while the server is down.
  const memberSubject = mock.claims.sub
  mock.claims.sub = randomUUID()
  const visitor = await auth({ action: 'start' })
  const suspended = await callback(visitor.cookie, await authorize(visitor.cookie), '/#/')
  await stopServer()
  // Verify the actual output of the isolated compiler against the offline catalog.
  let stored
  if (postgres) {
    stored = JSON.parse(execFileSync('docker', [
      'exec', '-i', postgres, 'psql', '-U', 'postgres', '-qAt',
      '-v', 'ON_ERROR_STOP=1', '-v', 'id=' + pinned.id, '-v', 'uid=' + suspended.me.id,
    ], {
      input: "UPDATE qk_users SET suspended=true WHERE id=:'uid'; SELECT source FROM qk_versions WHERE id=:'id';",
      encoding: 'utf8',
    }))
  } else {
    // Preserve 64-bit game seeds when editing the test account.
    const snapshot = JSON.parse(
      require('node:fs').readFileSync(storage.QK_DATA, 'utf8'),
      (_, value, context) =>
        Number.isInteger(value) && !Number.isSafeInteger(value) ? JSON.rawJSON(context.source) : value,
    )
    assert.equal(snapshot.format, 'QK++/snapshot')
    assert.equal(snapshot.version, 2)
    snapshot.data.users[suspended.me.id].suspended = true
    writeFileSync(storage.QK_DATA, JSON.stringify(snapshot))
    stored = snapshot.data.social.rules.find((r) => r.id === pinned.id)
    assert(!('builds' in snapshot.data))
  }
  assert.deepEqual(stored.project, project)
  assert.deepEqual(stored.artifact.rules, JSON.parse(source('rules/events.json')).doubt)
  await new Promise((resolve) => compiler.close(resolve))
  await startServer(host.me.id)
  await t.test('a suspended Google account cannot resume its session or sign in again', async () => {
    const blocked = await auth({ action: 'start' }, suspended.cookie)
    assert.equal(blocked.me.guest, true)
    await callback(blocked.cookie, await authorize(blocked.cookie))
  })
  mock.claims.sub = memberSubject
  await t.test('Google login after restart and deletion require the correct subject', async () => {
    const client = await connect(member.cookie)
    assert.deepEqual((await client('me')).providers, ['google'])
    await client('users.edit', { name: member.me.name, iconRgba })
    const edited = (await client('me')).iconUrl
    assert.notEqual(edited, member.me.iconUrl)
    await getIcon(edited)
    const book = await client('stats.book')
    assert(book.entries.some((e) => e.number === '47'))
    assert.equal(book.total, 38)
    assert.equal(book.missing.length, book.total)
    assert.deepEqual(book.missing.slice(0, 6), ['2', '3', '5', '7', '11', '13'])
    assert(book.missing.includes('73'))
    assert(!book.missing.includes('37'))
    assert(!book.missing.includes('113'))
    const badges = await client('stats.awards')
    assert.equal(badges.length, 23)
    assert.equal(badges.filter((b) => b.name === '？？？').length, 2)
    assert(badges.some((b) => b.name === 'グロタンディーク' && b.at === null))
    for (const name of ['初勝利', '瞬殺', '初めての出会い', '新種発見', 'ノードロー', 'メルセンヌ', 'フェルマー']) {
      assert(badges.some((b) => b.name === name && b.at), name)
    }
    assert.deepEqual((await playThree(client))[member.me.id].achievements, [])
    await client.close()
    const guest = await auth({ action: 'start' })
    const again = await callback(guest.cookie, await authorize(guest.cookie), '/#/')
    assert.equal(again.me.id, member.me.id)
    assert.equal(again.me.name, member.me.name)
    assert.equal(again.me.iconUrl, edited)
    const sub = mock.claims.sub
    mock.claims.sub = randomUUID()
    await callback(again.cookie, await authorize(again.cookie, 'delete'), '/#/user/settings/auth-error')
    mock.claims.sub = sub
    const deleted = await callback(again.cookie, await authorize(again.cookie, 'delete'), '/#/')
    assert.equal(deleted.me.guest, true)
    await getIcon(edited, 404)
    assert.equal((await auth({ action: 'start' }, member.cookie)).me.guest, true)
    const fresh = await callback(deleted.cookie, await authorize(deleted.cookie), '/#/')
    assert.notEqual(fresh.me.id, member.me.id)
    assert.equal(fresh.me.name, fresh.me.handle)
    assert.equal(fresh.me.iconUrl, undefined)
    const admin = await connect(host.cookie)
    const profile = await admin('users.profile', { handle: fresh.me.handle })
    assert(!('providers' in profile) && !JSON.stringify(profile).includes(sub))
    await admin.close()
  })
  await t.test(
    'X linking checks current credentials, unique ownership and session rotation',
    async () => {
      const x = '/api/auth/x'
      const user = await account('linked1')
      await post(x, { action: 'link', password: randomUUID() }, user.cookie, false)
      const linked = await callback(
        user.cookie,
        await authorize(user.cookie, 'link', x, user.password),
        '/#/user/settings',
      )
      assert.deepEqual(linked.me.providers, ['x'])
      assert.equal(linked.me.emailVerified, true)
      await callback(
        host.cookie,
        await authorize(host.cookie, 'link', x, host.password),
        '/#/user/settings/auth-error',
      )
      const visitor = await auth({ action: 'start' })
      const same = await callback(
        visitor.cookie,
        await authorize(visitor.cookie, 'login', x),
        '/#/',
      )
      assert.equal(same.me.id, user.me.id)
      const removed = await auth(
        { action: 'unlink', provider: 'x', password: user.password },
        same.cookie,
      )
      assert.deepEqual(removed.me.providers, [])
      assert((await auth({ action: 'start' }, linked.cookie)).me.guest)
    },
  )
  await t.test('reset codes work once and revoke all sessions', async () => {
    const user = await account('reset1')
    const { email } = user
    const request = { action: 'reset', email }
    const guest = await auth({ action: 'start' })
    const count = mock.mail.length
    const missing = await post(
      '/api/mail',
      { action: 'reset', email: 'missing@example.invalid' },
      guest.cookie,
    )
    assert.deepEqual(missing.me, {})
    const accepted = await post('/api/mail', request, guest.cookie)
    assert.deepEqual(accepted, missing)
    for (
      let n = 0;
      n < 100 && !mock.mail.slice(count).some((m) => m.subject.includes('再設定'));
      n++
    )
      await wait(20)
    const messages = mock.mail.slice(count).filter((m) => m.subject.includes('再設定'))
    assert.deepEqual(messages.map((m) => m.to), [[email]])
    const code = mock.code(email)
    assert(code)
    const reset = { ...request, code, newPassword: randomUUID() }
    const invalid = { ...reset, code: 'invalid' }
    const wrong = await post('/api/session', invalid, guest.cookie, false)
    const unknown = await post('/api/session', { ...invalid, email: 'missing@example.invalid' }, guest.cookie, false)
    assert.match(wrong.error, /確認コード/)
    assert.deepEqual(wrong, unknown)
    const result = await auth(reset, guest.cookie)
    assert(result.me.guest)
    await post('/api/session', reset, result.cookie, false)
    assert((await auth({ action: 'start' }, user.cookie)).me.guest)
    assert.equal(
      (await auth({ action: 'login', email, password: reset.newPassword })).me.id,
      user.me.id,
    )
  })
  // Registration, friends and clubs.
  let owner = await connect(host.cookie),
    peer = await connect(other.cookie)
  await t.test('icons persist across restart and obsolete URLs stop serving images', async () => {
    assert.equal((await owner('me')).iconUrl, iconUrl)
    assert.equal((await peer('play.room', eventRoom)).players[0].iconUrl, iconUrl)
    await getIcon(iconUrl)
    await owner('users.edit', profileEdit)
    assert.equal((await owner('me')).iconUrl, iconUrl)
    await owner('users.edit', { ...profileEdit, iconRgba: Buffer.alloc(65536).toString('base64') })
    const next = (await owner('me')).iconUrl
    assert.notEqual(next, iconUrl)
    await getIcon(iconUrl, 404)
    await getIcon(next)
    await owner('users.edit', { ...profileEdit, iconRgba: null })
    await getIcon(next, 404)
    const cleared = await owner('me')
    assert.equal(cleared.icon, 'Q')
    assert.equal(cleared.iconUrl, undefined)
  })
  await t.test('only the admin can read persisted feedback after restart', async () => {
    await peer('feedback.list', {}, false)
    const { items, more } = await owner('feedback.list')
    assert.equal(more, false)
    assert.deepEqual(items.map(f => [f.handle, f.message]), [
      [other.me.handle, '登録者からの感想'],
      [null, '使い方\nここを改善してほしい'],
    ])
    const before = { before: items[0].id }
    await peer('feedback.list', before, false)
    assert.deepEqual((await owner('feedback.list', before)).items, items.slice(1))

    // A full page, followed by a new arrival, must not skip or repeat older messages.
    for (let i = 0; i < 7; i++) {
      const sender = await connect((await auth({ action: 'start' })).cookie)
      for (let j = 0; j < 3; j++) await sender('feedback.add', { message: String(i * 3 + j) })
      if (i === 0) await sender('feedback.add', { message: 'rate limited' }, false)
      await sender.close()
    }
    const latest = await owner('feedback.list')
    assert(latest.more)
    assert.equal(latest.items.length, 20)
    await peer('feedback.add', { message: '追加の感想' })
    const older = await owner('feedback.list', { before: latest.items.at(-1).id })
    assert.equal(older.more, false)
    assert.equal(older.items[0].message, '0')
    assert.deepEqual(older.items.slice(1), items)
  })
  await owner('rules.build', { project }, false)
  await owner('play.create', build, false)
  const [savedBots] = await peer('play.templates')
  assert.equal(savedBots.publications[1].id, work.id)
  const restored = await peer('play.create', { template: savedBots.id })
  const savedGame = await peer('play.room', restored)
  assert.equal(savedGame.config.ranked, false)
  assert.deepEqual(savedGame.players.slice(1).map(p => p.botId), ['easy', work.id, otherBot.id])
  await peer('play.leave', restored)
  await peer('play.deleteTemplate', { template: savedBots.id })
  await owner('rules.delete', otherBot)
  await owner('rules.delete', forDoubt)
  const savedBuild = await peer('rules.get', pinned)
  assert.deepEqual(savedBuild.project, project)
  assert.equal(savedBuild.buildId, pinned.id)
  assert(!('artifact' in savedBuild))
  await trial(peer, 2, { op: 'events.start', buildId: savedBuild.buildId })
  await peer('trial.close', { slot: 2 })
  compiler = await listen(compilerPath)
  await owner('rules.delete', pinned)
  const frozen = await peer('events.get', templateLeague)
  assert.deepEqual(frozen.eventPreset, ruleSnapshot.eventBundle.preset)
  assert.equal(frozen.config.ranked, false)
  assert(!JSON.stringify(frozen).includes('"wasm"'))
  await peer('events.cancel', templateLeague)
  await peer('play.create', { buildId: savedBuild.buildId }, false)
  assert.equal((await owner('play.room', mine)).players[1].botKind, 'custom')
  await owner('play.config', { ...mine, config: { first: 1 } })
  await owner('play.start', mine)
  await wait(1600)
  const botLog = (await owner('play.room', mine)).eventView.log
  assert.equal(botLog[0].text, '%')
  await owner('play.leave', mine)
  const players = [owner, peer]
  const observer = await owner('play.room', { ...eventRoom, spectator: true })
  assert.equal(observer.eventView.log[0].id, undefined)
  assert.equal(observer.eventView.field[0].cards[0], '?')
  assert.equal(observer.eventView.actions.length, 0)
  assert(observer.eventView.hands.flat().every((c) => c.card === '?' && c.id === null))
  const ownPlay = (await players[acting]('play.room', eventRoom)).eventView
  assert.equal(ownPlay.log[0].id, 'play')
  assert.equal(ownPlay.field[0].cards[0], hand[0].card)
  const opponent = players[1 - acting]
  assert.equal((await opponent('play.room', eventRoom)).eventView.log[0].id, undefined)
  await opponent('play.action', eventAction, false)
  await players[acting]('play.action', { ...eventRoom, index: 1, action: { id: 'doubt' } }, false)
  await opponent('play.action', { ...eventRoom, index: 1, action: { id: 'collect' } }, false)
  await opponent('play.action', { ...eventRoom, index: 1, action: { id: 'doubt' } })
  const revealedEvent = (await opponent('play.room', eventRoom)).eventView
  assert.equal(revealedEvent.field[0].cards[0], hand[0].card)
  await players[revealedEvent.turn]('play.action', {
    ...eventRoom,
    index: 2,
    action: { id: 'collect' },
  })
  await peer('play.leave', { ...eventRoom, expectedPhase: 'playing' })
  assert.deepEqual((await owner('play.room', eventRoom)).eventView.ranks, [1, 2])
  const fieldGame = (await owner('stats.history', { firstCards: 1 })).find(g => g.id === eventRoom.id)
  assert.deepEqual(fieldGame.fields, [{ cards: 1, turns: 1 }])
  assert.equal(fieldGame.moreFields, false)
  assert(!(await owner('stats.history', { firstCards: 2 })).some(g => g.id === eventRoom.id))
  const rates = await owner('play.estimates', eventRoom)
  assert.deepEqual(rates, await peer('play.estimates', eventRoom))
  assert.equal(rates.from, 0)
  assert.equal(rates.history.length, 5)
  assert.match(rates.estimate, /bot対局[1-9]/)
  assert.deepEqual(rates.history.at(-1), [100, 0])
  for (const row of rates.history) assert(Math.abs(row[0] + row[1] - 100) < 0.001)
  const rewind = async (replayIndex) =>
    (await owner('play.room', { ...eventRoom, spectator: true, replayIndex })).eventView
  assert.equal((await rewind(0)).field.length, 0)
  const covered = await rewind(1)
  assert.equal(covered.field[0].cards[0], '?')
  assert.equal(covered.actions.length, 0)
  assert.equal(covered.log.length, 1)
  assert.equal((await rewind(2)).field[0].cards[0], hand[0].card)
  const nextEventRoom = await owner('play.rematch', eventRoom)
  await peer('play.ready', { ...nextEventRoom, ready: true })
  await owner('play.start', nextEventRoom)
  const nextGame = await peer('play.room', nextEventRoom)
  assert.equal(nextGame.round, 2)
  assert.equal(nextGame.eventView.revision, 0)
  assert.equal(nextGame.eventView.field.length, 0)
  assert.equal(nextGame.eventView.hands[1].length, 26)
  await peer('play.leave', { ...nextEventRoom, expectedPhase: 'playing' })
  await owner('me')
  await owner('users.search', { attempt: 'ot' })
  await owner('users.profile', { handle: 'other1' })
  await owner('users.edit', {
    name: 'First',
    favorite: '47',
    bio: 'test',
    icon: 'A',
  })
  await owner('prefs.save', { keys: true })
  await owner('users.privacy', {
    profile: 'public',
    book: 'private',
    history: 'friends',
    online: 'friends',
  })
  await owner('users.follow', { id: other.me.id, follow: true })
  await peer('users.follow', { id: host.me.id, follow: true })
  await owner('notices.list')
  await owner('notices.read')
  await owner('users.search', { filter: 'friends' })
  const club = await owner('clubs.save', { name: 'First club', admission: 'request' })
  await peer('clubs.join', club)
  const pending = await peer('clubs.get', club)
  assert(pending.requested && !pending.joined && !pending.pending)
  assert.equal((await owner('clubs.get', club)).pending[0].id, other.me.id)
  const privateClubRoom = await owner('play.create', { club: club.id })
  await peer('play.join', privateClubRoom, false)
  await peer('clubs.decide', { ...club, uid: other.me.id, approve: true }, false)
  await owner('clubs.decide', { ...club, uid: other.me.id, approve: true })
  await peer('play.join', privateClubRoom)
  const clubSetup = await owner('play.room', privateClubRoom)
  assert.equal(clubSetup.config.ranked, true)
  await peer('play.chat', { ...privateClubRoom, body: 'クラブ限定', setupRevision: clubSetup.setupRevision })
  await owner('play.config', { ...privateClubRoom, config: {}, setupRevision: clubSetup.setupRevision })
  await peer('play.chat', { ...privateClubRoom, body: '送信遅延', setupRevision: clubSetup.setupRevision }, false)
  await owner('play.config', { ...privateClubRoom, config: clubSetup.config, setupRevision: clubSetup.setupRevision }, false)
  const publicSetup = await peer('play.room', privateClubRoom)
  assert.equal(publicSetup.config.access, 'public')
  assert.deepEqual(publicSetup.chat, [])
  await peer('play.leave', { ...privateClubRoom, expectedPhase: 'playing' }, false)
  await peer('play.leave', { ...privateClubRoom, expectedPhase: 'waiting' })
  await owner('play.leave', privateClubRoom)
  assert((await peer('clubs.get', club)).joined)
  await owner('clubs.list')
  await owner('clubs.get', club)
  await owner('clubs.transfer', { ...club, uid: other.me.id })
  await owner('clubs.leave', club)
  // Room templates and a human match, including a rejected stale action.
  const original = await owner('rules.build', { project })
  const created = await owner('rules.save', { name: 'bluff', ...original, previous: '' })
  const listing = (await owner('rules.list')).find(r => r.id === created.id)
  assert.equal(listing.format, 'toml')
  assert(!listing.project)
  const edited = await owner('rules.build', { project: { ...project, toml: project.toml + '\n# v2' } })
  const updated = await owner('rules.save', { name: 'bluff', ...edited, previous: created.id })
  await owner('rules.save', { name: 'bluff', ...original, previous: '' }, false)
  await owner('rules.save', { name: 'bluff', ...original, previous: created.id }, false)
  const published = await owner('rules.get', created)
  assert.deepEqual(published.project, project)
  assert.equal(published.latest, updated.id)
  assert.equal(published.history.length, 2)
  await owner('rules.delete', updated)
  const rule = await owner('rules.save', { name: 'sample', ...original })
  const revision = await owner('rules.save', { name: 'sample', previous: rule.id, ...edited, summary: '配札を調整' })
  const beforeUpdate = await peer('rules.get', rule)
  assert.equal(beforeUpdate.project.toml, project.toml)
  assert.equal(beforeUpdate.latest, revision.id)
  assert.equal(beforeUpdate.own, false)
  assert.equal(beforeUpdate.history.length, 2)
  assert.equal(beforeUpdate.history[0].summary, '配札を調整')
  const catalog = await owner('rules.list')
  const listed = catalog.find(r => r.id === revision.id)
  assert.equal(listed.format, 'toml')
  assert.deepEqual(listed.history, beforeUpdate.history)
  assert.deepEqual(listed.history.map(r => r.id), [revision.id, rule.id])
  assert(!listed.project && listed.history.every(r => !r.project))
  const shared = (await peer('rules.list')).find(r => r.id === revision.id)
  assert.equal(shared.own, false)
  assert.equal(listed.own, true)
  assert.deepEqual(shared.history, listed.history)
  assert(!catalog.some(r => r.id === rule.id))
  await owner('rules.save', { name: 'sample', ...original, previous: rule.id }, false)
  await peer('rules.delete', { ...rule, latest: revision.id }, false)
  await owner('rules.delete', { ...rule, latest: revision.id })
  const remaining = (await peer('rules.list')).find(r => r.id === revision.id)
  assert.deepEqual(remaining.history.map(r => r.id), [revision.id])
  await owner('rules.get', rule, false)
  assert.equal((await owner('rules.get', revision)).version, 2)
  await owner('rules.delete', revision)
  const room = await owner('play.create')
  assert.equal((await owner('play.room', room)).config.ranked, true)
  await owner('play.config', {
    ...room,
    config: { ranked: false, clock: { mode: 'none', seconds: 0, increment: 0 }, first: 0 },
  })
  const botRevision = (await owner('play.room', room)).setupRevision
  const bots = { ...room, level: 1, count: 3, setupRevision: botRevision }
  await owner('play.bot', bots)
  await owner('play.bot', bots, false)
  const withBots = await owner('play.room', room)
  assert.equal(withBots.players.length, 4)
  const changeBot = { ...room, seat: 2, level: 4, setupRevision: withBots.setupRevision }
  await owner('play.bot', { ...changeBot, seat: 0 }, false)
  await owner('play.bot', changeBot)
  await owner('play.bot', changeBot, false)
  const changedBots = await owner('play.room', room)
  assert.deepEqual(changedBots.players.map((p) => p.level), [0, 1, 4, 1])
  assert.equal(changedBots.config.first, 0)
  await owner('play.remove', { ...room, seat: 3 })
  await owner('play.remove', { ...room, seat: 2 })
  await owner('play.saveTemplate', { ...room, name: 'demo' })
  const [tpl] = await owner('play.templates')
  await owner('play.remove', { ...room, seat: 1 })
  const templateRevision = (await owner('play.room', room)).setupRevision
  await owner('play.applyTemplate', { ...room, template: tpl.id, setupRevision: templateRevision - 1 }, false)
  await owner('play.applyTemplate', { ...room, template: tpl.id, setupRevision: templateRevision })
  await owner('play.deleteTemplate', { template: tpl.id })
  await owner('play.remove', { ...room, seat: 1 })
  await owner('play.invite', { ...room, uid: other.me.id })
  await peer('play.join', room)
  await owner('play.lobby')
  await owner('play.seat', { ...room, from: 0, to: 1 })
  await owner('play.seat', { ...room, from: 0, to: 1 })
  const { setupRevision } = await owner('play.room', room)
  await peer(
    'play.ready',
    { ...room, ready: true, setupRevision: setupRevision + 1 },
    false,
  )
  await peer('play.ready', { ...room, ready: true, setupRevision })
  await owner('play.chat', { ...room, body: 'よろしく' })
  await owner('play.start', room)
  await peer('play.leave', { ...room, expectedPhase: 'waiting' }, false)
  const underway = await owner('play.room', room)
  assert.equal(underway.phase, 'playing')
  assert.equal(underway.custom, false)
  assert.equal(underway.view, null)
  assert.equal(underway.eventView.log.length, 0)
  assert(underway.eventView.players.every((p) => p.active))
  owner.activity = undefined
  await owner('play.action', { ...room, index: 0, action: { id: 'draw' } })
  await owner('me')
  assert.deepEqual(owner.activity, { table: true, lobby: false, notices: false })
  await owner(
    'play.action',
    { ...room, index: 0, action: { id: 'pass' } },
    false,
  )
  await owner('play.action', { ...room, index: 1, action: { id: 'pass' } })
  await peer('play.leave', { ...room, expectedPhase: 'playing' })
  await owner('play.room', room)
  const regular = await owner('play.review', { ...room, index: 1, history: true })
  assert.equal(regular.history.length, 4)
  await owner('play.estimates', room, false)
  const checked = await owner('play.decisions', { ...room, indices: [0, 1], level: 5 })
  assert.equal(checked[1].options, regular.candidates.length)
  assert.equal(checked[1].comment, regular.comment)
  assert.equal(checked[1].mistake, regular.mistake)
  await owner('play.review', { ...room, index: 1, level: 1 })
  const line = [{type:'draw'}, {type:'pass'}]
  const alternate = await owner('play.review', { ...room, index: 0, line, history: true })
  assert.equal(alternate.history.length, 3)
  assert.equal(alternate.view.log[0].drawn[0], regular.view.log[0].drawn[0])
  await owner('play.review', { ...room, index: 1, line }, false)
  assert.deepEqual(await owner('play.review', { ...room, index: 1, history: true }), regular)
  const branch = await owner('play.branch', {...room, index: 1, level: 1})
  const branched = await owner('play.room',branch)
  assert.equal(branched.practiceFrom, 1)
  assert(branched.practice)
  assert.equal(branched.view, null)
  assert.equal(branched.eventView.revision, 1)
  assert(branched.eventView.actions.some((a) => a.id === 'draw' && !a.enabled))
  await owner('play.leave',branch)
  const [latest] = await peer('stats.history', { scope: 'all' })
  assert.equal(latest.id, room.id)
  assert.equal(latest.moves, 0)
  assert.equal(latest.turns, 1)
  assert.deepEqual(latest.fields, [])
  assert.equal(latest.moreFields, false)
  const singleOpenings = await peer('stats.history', { scope: 'all', firstCards: 1 })
  assert(singleOpenings.every(g => g.fields[0].cards === 1 && g.id !== room.id))
  assert.deepEqual(latest.players.map(p => [p.id, p.rank, p.left]), [
    [host.me.id, 1, false], [other.me.id, 2, true],
  ])
  assert(!('votes' in latest) && !('stars' in latest) && !('hall' in latest))
  const rematch = await owner('play.rematch', room)
  assert.equal((await owner('play.room', rematch)).previousId, room.id)
  const solo = await owner('play.solo', { level: 1 })
  await owner('play.solo', { level: 2 }, false)
  const soloView = await owner('play.room', solo)
  assert.equal(soloView.config.access, 'public')
  assert.equal(soloView.config.clock.mode, 'perTurn')
  assert.equal(soloView.config.clock.seconds, 60)
  assert.equal(soloView.timer.deadline - soloView.timer.since, 60_000)
  assert.equal(soloView.config.ranked, true)
  assert.equal(soloView.players[1].botRating, 1425)
  const spectator = await peer('play.room', { ...solo, spectator: true })
  assert(spectator.eventView.hands.flat().every(c => c.card === '?'))
  assert(spectator.eventView.deck.every(c => c === '?'))
  await owner('play.leave', solo)
  // Continue in a fresh rate window and verify the waiting rematch survived.
  await stopServer()
  await startServer(host.me.id)
  owner = await connect(host.cookie)
  peer = await connect(other.cookie)
  assert.deepEqual(await owner('play.rematch', room), rematch)
  const position = {
    hands: [['5', '7', '3'], ['K']],
    deck: [],
    turn: 0,
    settings: {},
    revolution: false,
  }
  for (const count of [1, 17]) {
    await owner.invalid('play.practice', {
      position: { ...position, hands: Array(count).fill(['3']) },
      level: 2,
      seat: 0,
    })
  }
  const practice = await owner('play.practice', { position, level: 2, seat: 0 })
  assert.equal((await owner('play.room', practice)).config.ranked, false)
  assert.equal((await owner('play.room', practice)).practice, true)
  await owner('play.leave', practice)
  const composite = await owner('play.practice', {
    position: {
      ...position,
      hands: [['6', '2', '3'], ['K']],
      settings: { preset: 'composite', allow: [] },
    },
    level: 2,
    seat: 0,
  })
  const setup = await owner('play.room', composite)
  assert.equal(setup.config.settings.preset, 'composite')
  assert.equal(setup.config.settings.presetVersion, 'v1')
  assert.deepEqual(setup.config.settings.allow, [])
  const cardId = (card) => setup.eventView.hands[0].find(c => c.card === card).id
  await owner('play.action', {
    ...composite,
    index: 0,
    action: {
      id: 'play', rows: { factors: 2 },
      cards: { cards: [cardId('6')], 'factors.0.base': [cardId('2')], 'factors.1.base': [cardId('3')] },
    },
  })
  assert.deepEqual((await owner('play.room', composite)).view.rank, [0, 1])
  // Number records, projector and encyclopedia.
  await owner('math.mark', {
    kind: 'lookup',
    number: '1001',
    factors: ['7', '11', '13'],
  })
  await owner('math.mark', { kind: 'lookup', number: '1213' })
  const screen = await owner('math.cast', {
    frame: {
      audience: 'analysis',
      recent: ['2席　QK'],
      analysis: { rates: [51.5, 48.5], moves: ['パス'] },
      values: [100, 200],
      seat: 0,
      running: false,
      reading: {
        number: '1213',
        verdict: '素数',
        detail: '',
        prime: true,
        mistake: false,
      },
    },
  })
  const cast = await peer('math.screen', screen)
  assert.deepEqual(cast.frame.analysis.moves, ['パス'])
  await owner('math.cast', { ...screen, close: true })
  await owner('stats.profile')
  const book = await owner('stats.book')
  const detail = await owner('stats.detail', { number: '1213' })
  const firstEncounter = detail.personal.at(-1)
  const emptyPage = await owner('stats.detail', { number: '1213', offset: detail.total })
  assert.deepEqual(emptyPage.personal, [])
  assert.deepEqual(emptyPage.earliest, firstEncounter)
  assert.deepEqual(emptyPage.recipes, detail.recipes)
  const overview = await owner('stats.book', { view: 'summary' })
  assert.equal(overview.matched, book.entries.length)
  const matches = await owner('stats.book', { view: 'page', filter: { digits: '1213', size: 4 } })
  assert.equal(matches.matched, 1)
  assert.equal(matches.entries[0].number, '1213')
  const sky = await owner('stats.book', { view: 'sky' })
  assert(sky.stars.some(([n]) => n === '1213'))
  assert.deepEqual(sky.entries, [])
  const entry = book.entries.find((e) => e.number === '1213')
  assert.equal(entry.first, firstEncounter.at)
  assert.equal(entry.firstKind, firstEncounter.kind)
  assert(entry.first <= entry.last)
  const personal = await owner('stats.history')
  const oldest = await owner('stats.history', { filter: { sort: 'old' } })
  assert.deepEqual(oldest.map(g => g.id), personal.map(g => g.id).reverse())
  assert.deepEqual(await owner('stats.history', { before: personal[0].id }), personal.slice(1))
  const passes = await owner('stats.history', { search: { by: 'self', kind: 'pass' } })
  assert.deepEqual(passes.find((g) => g.id === room.id).search.hits.map((h) => h.step), [2])
  const draws = await peer('stats.history', { search: { by: 'other', kind: 'draw' } })
  assert.equal(draws.find((g) => g.id === room.id).search.hits[0].step, 1)
  await owner('stats.numbers')
  const configured = (await playThree(owner))[host.me.id]
  assert.deepEqual(configured.hnp, [])
  assert.deepEqual(configured.discoveries, [])
  assert(configured.achievements.includes('瞬殺'))
  assert(!configured.achievements.includes('新種発見'))
  assert((await owner('stats.awards')).some((b) => b.name === '瞬殺' && b.at))
  const ranked = await owner('play.create')
  await owner('play.config', { ...ranked, config: { ranked: true, first: 0, spectatorHands: true } })
  await owner('play.bot', { ...ranked, level: 3 })
  await peer('play.join', ranked)
  const audience = await connect((await auth({ action: 'start' })).cookie)
  const publicGames = await audience('stats.history', { scope: 'all' })
  assert(publicGames.every(g => g.public && ![practice.id, ranked.id, rematch.id].includes(g.id)))
  assert(publicGames.some(g => g.id === solo.id))
  const sharedGame = publicGames.find(g => g.id === room.id)
  assert.equal(sharedGame.rank, null)
  assert.equal(sharedGame.players[0].id, '')
  assert.equal(sharedGame.players[0].handle, '')
  assert.equal(sharedGame.players[0].name, '非公開')
  assert.equal(sharedGame.players[1].id, other.me.id)
  const anonymous = await audience('stats.history', { scope: 'all', filter: { q: '@' + host.me.handle } })
  assert(!anonymous.some(g => g.id === room.id))
  const publicPasses = await audience('stats.history', { scope: 'all', search: { kind: 'pass' } })
  assert.deepEqual(publicPasses.find(g => g.id === room.id).search.hits.map(h => h.step), [2])
  assert(!publicPasses.some(g => g.id === solo.id))
  const summary = (await audience('play.lobby')).rooms.find((r) => r.id === ranked.id)
  assert(summary.ranked && summary.official && summary.spectatorHands && !summary.openHands)
  await peer('play.ready', { ...ranked, ready: true }, false)
  const rankedSetup = await peer('play.room', ranked)
  await peer('play.ready', { ...ranked, ready: true, setupRevision: rankedSetup.setupRevision })
  await owner('play.start', ranked)
  await owner('play.chat', { ...ranked, body: '観戦中' })
  await owner('play.action', { ...ranked, index: 0, action: { id: 'draw' } })
  const liveRoom = await owner('play.room', ranked)
  const watched = await audience('play.room', { ...ranked, spectator: true })
  assert.ok(!('delay' in watched))
  assert.equal(watched.eventView.revision, 1)
  assert.deepEqual(watched.timer, liveRoom.timer)
  assert.equal(watched.chat[0].body, '観戦中')
  assert.equal(watched.key, undefined)
  assert.equal(watched.eventView.log[0].text, 'D(?)')
  assert(watched.eventView.hands.flat().every((c) => c.card !== '?' && c.id === null))
  assert(watched.eventView.deck.every((c) => c === '?'))
  assert(liveRoom.eventView.hands[1].every((c) => c.card === '?'))
  const sameUser = await owner('play.room', { ...ranked, spectator: true })
  assert(sameUser.eventView.hands.flat().every((c) => c.card === '?'))
  await audience('play.chat', { ...ranked, body: '閲覧のみ' }, false)
  await audience.close()
  await peer('play.leave', ranked)
  await owner('play.leave', ranked)
  const [recent] = await peer('stats.history', { scope: 'all' })
  assert.equal(recent.id, ranked.id)
  assert(recent.bot && recent.ranked)
  assert(recent.players.every(p => Number.isInteger(p.rating) && Number.isInteger(p.delta)))
  assert.equal(recent.players.find(p => p.id === other.me.id).rating, recent.rating)
  const older = await peer('stats.history', { scope: 'all', before: recent.id })
  assert.deepEqual(older.map(g => g.id), publicGames.map(g => g.id))
  const beforeSolo = await peer('stats.history', { scope: 'all', before: solo.id })
  assert.equal(beforeSolo[0].id, room.id)
  assert.deepEqual(await peer('stats.history', { scope: 'all', before: practice.id }), [])
  const { ratings, rank } = await owner('stats.profile')
  assert.equal(rank, '未認定')
  assert.equal(ratings['standard:3'].games, 1)
  const leaders = async (key) => (await owner('stats.leaders', { key })).ratings
  const multiplayer = await leaders('standard:3')
  assert.equal(multiplayer.length, 2)
  assert.deepEqual(await leaders('standard:4'), multiplayer)
  assert.equal(ratings['standard:2'].games, 1)
  const singles = await leaders('standard:2')
  assert.deepEqual(singles.map(([, player]) => player.id), [host.me.id])
  // An actual exchange. The same joker recipe can have different values.
  const exchange = await owner('play.create')
  await owner('play.config', {
    ...exchange, config: { first: 0, settings: { handSize: 4, deck: '8*X' } },
  })
  await peer('play.join', exchange)
  await peer('play.ready', { ...exchange, ready: true })
  await owner('play.start', exchange)
  for (const [index, jokers] of [[2, 3], [3, 7], [4, 1]].entries()) {
    const seat = index % 2
    const client = seat ? peer : owner
    const ids = (await client('play.room', exchange)).eventView.hands[seat].slice(0, 2).map(c => c.id)
    await client('play.action', {
      ...exchange, index, action: {
        id: 'play', cards: { cards: ids }, declarations: { [ids[0]]: jokers[0], [ids[1]]: jokers[1] },
      },
    })
  }
  const filter = { people: 2, matchType: 'human', preset: 'standard', days: 7 }
  const lead = await owner('stats.numbers', filter)
  assert.ok(!('tactic' in lead))
  assert.ok(!('strategy' in lead))
  assert.deepEqual(lead.lists, [[['23', 1], ['41', 1]], [], []])
  assert.deepEqual(lead.leads, [
    { starter: true, opening: true, firstCards: 2, size: 2, outcome: 'other', count: 1, wins: 1 },
  ])
  assert.deepEqual((await peer('stats.numbers', filter)).replySizes, [
    { size: 2, digits: 2, count: 1, answered: 1 },
  ])
  assert.deepEqual(await peer('stats.replies', { ...filter, size: 2, term: 'xx' }), {
    total: 1, rows: [{ cards: 'XX', number: '37', count: 1, answered: 1 }],
  })
  assert.deepEqual(await peer('stats.replies', { ...filter, scope: 'all', size: 2, byValue: true, offset: 1 }), {
    total: 2, rows: [{ cards: 'XX', number: '37', count: 1, answered: 1 }],
  })
  assert.deepEqual(await peer('stats.replies', { size: 2, term: '41' }), { total: 0, rows: [] })
  // Solve, check a new puzzle, publish and start a daily challenge.
  const puzzle = { id: 'cut' }
  const { items } = await owner('learn.catalog')
  const dailyPuzzle = await owner('learn.catalog', { dailyOnly: true })
  assert.deepEqual(dailyPuzzle.items, items.filter(p => p.id === dailyPuzzle.today))
  const attempt = await owner('learn.start', puzzle)
  assert.equal(attempt.puzzle.noCpuTurn, false)
  assert.deepEqual(attempt.puzzle, items.find(p => p.id === puzzle.id))
  for (const key of ['average', 'votes', 'vote']) assert(!(key in attempt.puzzle))
  assert.deepEqual(await owner('learn.start', puzzle), attempt)
  const poll = async (ticket) => {
    for (let i = 0; i < 50; i++) {
      await wait(100)
      const state = await owner('learn.poll', ticket)
      if (state.ready) return state
    }
    assert.fail('詰めの計算が時間内に完了しませんでした。')
  }
  const ticket = await owner('learn.move', {
    nonce: attempt.nonce,
    action: { type: 'play', cards: ['5', '7'] },
  })
  await poll(ticket)
  const turn = await owner('learn.apply', ticket)
  const shown = await owner('learn.reveal', { nonce: turn.nonce })
  assert.equal(shown.gaveUp, true)
  assert.ok(!('study' in shown))
  assert.deepEqual(await owner('learn.start', puzzle), shown)
  const retry = await owner('learn.start', { ...puzzle, restart: true })
  assert.equal(retry.finished, false)
  assert.deepEqual(retry.log, [])
  const proof = await owner('learn.verify', { position })
  await poll(proof)
  await owner('learn.publish', { ...proof, title: 'example' })
  await owner.invalid('learn.verify', { position: { ...position, noCpuTurn: true } })
  const restricted = { ...position, hands: [position.hands[0], []], noCpuTurn: true }
  await owner('learn.verify', { position: { ...restricted, noCpuTurn: 'true' } }, false, true)
  const restrictedProof = await owner('learn.verify', { position: restricted })
  assert.equal((await poll(restrictedProof)).proof.winner, 0)
  const challenge = await owner('learn.publish', { ...restrictedProof, title: 'keep turn' })
  const puzzles = await owner('learn.catalog')
  assert.ok(!('recent' in puzzles))
  assert.equal(puzzles.items.find((p) => p.id === challenge.id).noCpuTurn, true)
  const activePuzzle = await owner('learn.start', challenge)
  assert.deepEqual(activePuzzle.hands, restricted.hands)
  const handoff = await owner('learn.move', { nonce: activePuzzle.nonce, action: { type: 'pass' } })
  await poll(handoff)
  const loss = await owner('learn.apply', handoff)
  assert.equal(loss.finished, true)
  assert.equal(loss.won, false)
  assert.equal(loss.gaveUp, false)
  assert.equal(loss.position.noCpuTurn, true)
  assert.deepEqual(loss.hands[1], [])
  assert.deepEqual(loss.position.hands, restricted.hands)
  assert.equal(loss.log.length, 1)
  const race = await owner('learn.race', { daily: true })
  const extra = await owner('learn.draw', { daily: true, id: race.id, step: 0 })
  await owner('learn.play', {
    daily: true,
    id: race.id,
    step: 1,
    action: { type: 'play', cards: [extra.hand[0]] },
  })
  await owner('learn.scores', { daily: true })
  await owner('stats.leaders')
  // Exercise both event workflows.
  const createEvent = (onsite) =>
    owner('events.create', {
      name: '大会',
      start: Date.now() + 60000,
      preset: 'standard',
      mode: 'league',
      onsite,
      spectatorHands: !onsite,
    })
  const series = await createEvent(false)
  const manager = { ...series, uid: other.me.id, grant: true }
  await peer('events.host', manager, false)
  await owner('events.chat', { ...series, body: '受付中' })
  assert.equal((await peer('events.get', series)).chat, undefined)
  await peer('events.chat', { ...series, body: '非参加者' }, false)
  await owner('events.host', manager)
  const seriesDetail = await peer('events.get', series)
  assert(seriesDetail.host)
  assert.equal(seriesDetail.chat[0].body, '受付中')
  const update = {
    ...series, version: seriesDetail.version, name: '二本先取', preset: 'standard', mode: 'league',
    start: seriesDetail.start, target: 2, config: {
      settings: { ...seriesDetail.config.settings, handSize: 6 },
      clock: { mode: 'fischer', seconds: 90, increment: 3 }, first: 1, ranked: true,
    },
  }
  await peer('events.update', update)
  await owner('events.update', update, false)
  await peer('events.bot', { ...series, level: 2 })
  await owner('events.enter', { ...series, enter: true })
  await owner('events.check', { ...series, checked: true })
  await peer('events.advance', series)
  const current = await owner('events.get', series)
  await owner('events.update', { ...update, version: current.version }, false)
  const initial = { id: current.tables[0].room }
  const waiting = await owner('play.room', initial)
  assert.equal(waiting.config.settings.handSize, 6)
  assert.equal(waiting.config.ranked, false)
  assert.equal(waiting.eventId, series.id)
  await owner('play.ready', { ...initial, ready: true })
  await owner('play.leave', initial)
  const nextBoard = (await peer('events.get', series)).tables[0]
  assert.equal(nextBoard.games[0].room, initial.id)
  assert.equal(nextBoard.winner, '')
  assert.notEqual(nextBoard.room, initial.id)
  assert.deepEqual((await owner('play.room', { id: nextBoard.room })).config.clock, update.config.clock)
  await peer('events.withdraw', series, false)
  await owner('events.withdraw', series)
  assert.equal((await peer('events.get', series)).status, 'ended')
  const cancel = await createEvent(true)
  await owner('events.cancel', cancel)
  for (const onsite of [true, false]) {
    const event = await createEvent(onsite)
    await owner('events.list')
    for (const target of [owner, peer]) {
      await target('events.enter', { ...event, enter: true })
      await target('events.check', { ...event, checked: true })
    }
    await owner('events.notify', event)
    await owner('events.advance', event)
    const { tables, spectatorHands } = await owner('events.get', event)
    assert.equal(spectatorHands, !onsite)
    if (!onsite) {
      const waiting = await owner('play.room', { id: tables[0].room })
      assert(waiting.config.spectatorHands)
      assert(waiting.config.ranked)
    }
    const table = { eventId: event.id, tableId: tables[0].id }
    await owner('events.table', table)
    await owner(onsite ? 'events.result' : 'events.forfeit', {
      ...table,
      winner: host.me.id,
    })
    await owner('events.get', event)
  }
  // The other player took ownership of the original club above. Each
  // manager enters three players. Only the organizer checks in whole teams.
  const secondClub = await owner('clubs.save', { name: 'Second club' })
  const teams = await owner('events.create', {
    name: '団体戦',
    start: Date.now() + 60000,
    preset: 'standard',
    mode: 'knockout',
    onsite: true,
    teamSize: 3,
  })
  for (const [manager, person, roster] of [
    [owner, host, secondClub],
    [peer, other, club],
  ]) {
    const members = [person.me.id]
    for (const role of ['middle', 'last']) {
      const player = await account(person.me.handle + role)
      const client = await connect(player.cookie)
      await client('clubs.join', roster)
      members.push(player.me.id)
      await client.close()
    }
    if (roster === club) {
      await manager('events.lineup', { ...teams, club: roster.id, members }, false)
      for (const uid of members.slice(1)) {
        await manager('clubs.decide', { ...roster, uid, approve: true })
      }
    }
    await manager('events.lineup', { ...teams, club: roster.id, members })
    await owner('events.check', { ...teams, club: roster.id, checked: true })
  }
  await owner('events.advance', teams)
  const openTeams = await owner('events.get', teams)
  assert.equal(openTeams.tables.length, 3)
  await owner('events.notify', { ...teams, tableId: openTeams.tables[0].id })
  for (const board of openTeams.tables) {
    await owner('events.result', {
      eventId: teams.id,
      tableId: board.id,
      winner: board.players[0],
    })
  }
  const final = await owner('events.get', teams)
  assert.equal(final.status, 'ended')
  assert.equal(final.teamStandings[0].boardWins, 3)
  // Two missed turns per disconnected player pause the table. Rejoin and resume.
  const short = await owner('play.create')
  await owner('play.config', {
    ...short,
    config: { clock: { mode: 'perTurn', seconds: 5, increment: 0 }, first: 0 },
  })
  await peer('play.join', short)
  await peer('play.ready', { ...short, ready: true })
  await owner('play.start', short)
  await Promise.all([owner.close(), peer.close()])
  await wait(25_000)
  const back = await connect(host.cookie)
  assert.equal((await back('play.room', short)).paused, true)
  assert((await back('play.lobby')).rooms.some(r => r.id === short.id && r.paused))
  const viewer = await connect((await auth({ action: 'start' })).cookie)
  assert(!(await viewer('play.lobby')).rooms.some(r => r.id === short.id))
  await back('play.resume', short)
  assert((await viewer('play.lobby')).rooms.some(r => r.id === short.id && !r.paused))
  await viewer.close()
  await back('play.leave', short)
  await back('users.edit', { ...profileEdit, iconRgba })
  const lastIcon = (await back('me')).iconUrl
  const handles = ['alpha', 'beta', 'gamma', 'delta', 'epsilon']
  const alpha = await account('alpha')
  await t.test('only the admin can start a single batch of official games', async () => {
    const member = await connect(alpha.cookie)
    await member('users.edit', { name: '既存の参加者', icon: 'A' })
    await member('admin.seed', {}, false)
    await member('admin.seedStatus', {}, false)
    const idle = await back('admin.seedStatus')
    assert.deepEqual(idle, { running: false, completed: 0, total: 55, error: null })
    const another = await connect(host.cookie)
    const jobs = await Promise.all([back('admin.seed'), another('admin.seed')])
    assert(jobs.every(job => job.running && job.total === 55))
    assert.equal((await member('stats.profile')).games, 0)
    await another.close()
    let status = jobs[0]
    while (status.running) {
      await wait(500)
      const next = await back('admin.seedStatus')
      assert.equal(next.error, null)
      assert(next.completed >= status.completed && next.completed <= next.total)
      status = next
    }
    assert.equal(status.completed, 55)
    assert.equal((await member('stats.profile')).ratedGames, 25)
    await member.close()
  })
  await back.close()
  await stopServer()
  await startServer(host.me.id)
  await t.test('seeded games have replays, ratings, encounters and awards after restart', async () => {
    const admin = await connect(host.cookie)
    const complete = { running: false, completed: 55, total: 55, error: null }
    assert.deepEqual(await admin('admin.seedStatus'), complete)
    assert.deepEqual(await admin('admin.seed'), complete)
    const matches = new Map()
    for (const handle of handles) {
      const user = await admin('users.profile', { handle })
      if (handle === 'alpha') {
        assert.equal(user.id, alpha.me.id)
        assert.equal(user.name, '既存の参加者')
        const loggedIn = await auth({ action: 'login', email: alpha.email, password: alpha.password })
        assert.equal(loggedIn.me.id, alpha.me.id)
      } else assert.equal(user.name, handle)
      assert.equal(user.profile.games, 25)
      assert.equal(user.profile.ratedGames, 25)
      assert(Object.keys(user.profile.awards).length > 0)
      const book = await admin('stats.book', { handle })
      assert(book.entries.some(e => e.hnp && e.prime && e.kinds.includes('play')))
      const history = await admin('stats.history', { handle })
      assert.equal(history.length, 25)
      for (const game of history) {
        assert(game.official && game.ranked && game.public && game.moves > 0 && !game.left)
        matches.set(game.id, game)
      }
    }
    assert.equal(matches.size, 55)
    const combinations = [handles, ...handles.flatMap((a, i) => handles.slice(i + 1).map(b => [a, b]))]
    const lineup = group => [...group].sort().join(',')
    for (const preset of schemas.Preset.enum) {
      const games = [...matches.values()].filter(game => game.preset === preset)
      assert.deepEqual(games.map(g => lineup(g.players.map(p => p.handle))).sort(),
        combinations.map(lineup).sort())
      const { id } = games.find(game => game.players.length === 5)
      const room = await admin('play.room', { id, spectator: true })
      assert.equal(room.phase, 'finished')
      assert.equal(room.view.rank.length, 5)
      assert(room.view.log.length && room.score)
      assert(!('key' in room))
      assert(Object.values(room.result).every(entry => !('hnp' in entry)))
    }
    await admin.close()
  })
  await t.test('login and unverified email requests do not disclose registered addresses', async () => {
    const guest = await auth({ action: 'start' })
    const available = 'available@example.invalid'
    const login = { action: 'login', password: randomUUID() }
    const register = { action: 'register', name: 'New', handle: 'newplayer', password: randomUUID() }
    const change = { action: 'change', password: other.password }
    for (const fields of [login, register, change]) {
      const cookie = fields === change ? other.cookie : guest.cookie
      async function failure(email, code) {
        const result = await post('/api/session', { ...fields, email, code }, cookie, false)
        assert.equal(result.cookie, cookie)
        return result.error
      }
      const error = await failure(available)
      assert.equal(await failure(host.email), error)
      if (fields === login) {
        assert.match(error, /メールアドレスまたはパスワード/)
        continue
      }
      assert.match(error, /確認コード/)
      await post('/api/mail', { action: 'verify', email: host.email }, cookie)
      const code = mock.code(host.email)
      assert(code)
      const incorrect = code === '00000000' ? '00000001' : '00000000'
      assert.equal(await failure(host.email, incorrect), error)
      assert.equal(await failure(available, incorrect), error)
      assert.match(await failure(host.email, code), /メールアドレスは使えません/)
      assert.equal(await failure(host.email, code), error)
    }
    assert.equal((await auth({ action: 'start' }, guest.cookie)).me.guest, true)
    assert.equal((await auth({ action: 'start' }, other.cookie)).me.email, other.email)
  })
  // Account lifecycle.
  const logout = await auth({ action: 'logout' }, host.cookie)
  const login = await auth(
    { action: 'login', email: host.email, password: host.password },
    logout.cookie,
  )
  const change = await auth(
    { action: 'change', email: host.email, password: host.password },
    login.cookie,
  )
  await auth({ action: 'delete', password: host.password }, change.cookie)
  await getIcon(lastIcon, 404, (await auth({ action: 'start' })).cookie)
  assert.deepEqual([...done].sort(), Object.keys(operations).sort())
  t.diagnostic(
    'WebSocket 操作 ' + done.size + ' 件の要求と成功時の応答を検証しました。',
  )
})
