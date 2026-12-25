// Local OpenID provider shared by contract and browser tests. Create a
// different signing key, client secret and subject for each isolated run.
const assert = require('node:assert/strict')
const { createHash, generateKeyPairSync, randomUUID, sign } = require('node:crypto')
const { once } = require('node:events')
const { createServer } = require('node:http')

async function mockAuth() {
  const { privateKey, publicKey } = generateKeyPairSync('rsa', {
    modulusLength: 2048,
  })
  const kid = randomUUID()
  const key = { ...publicKey.export({ format: 'jwk' }), kid }
  const encoded = (value) => Buffer.from(JSON.stringify(value)).toString('base64url')
  const grants = new Map()
  const mock = {
    claims: { sub: randomUUID() },
    xId: '3456789',
    mail: [],
    code(email) {
      return mock.mail
        .findLast((m) => m.to[0] === email && /[0-9]{8}/.test(m.text))
        ?.text.match(/[0-9]{8}/)[0]
    },
    cancel: false,
    exchanges: 0,
  }
  const server = createServer(async (req, res) => {
    const { pathname, searchParams: params } = new URL(req.url, issuer)
    res.setHeader('Content-Type', 'application/json')
    if (pathname === '/oauth2/v3/certs') return res.end(JSON.stringify({ keys: [key] }))
    if (pathname === '/emails') {
      assert.equal(req.headers.authorization, 'Bearer ' + env.QK_RESEND_API_KEY)
      let body = ''
      for await (const chunk of req) body += chunk
      const message = JSON.parse(body)
      assert.equal(message.from, env.QK_MAIL_FROM)
      mock.mail.push(message)
      return res.end(JSON.stringify({ id: randomUUID() }))
    }
    if (pathname === '/2/users/me') {
      assert.equal(req.headers.authorization, 'Bearer test-access')
      return res.end(JSON.stringify({ data: { id: mock.xId } }))
    }
    const x = pathname.startsWith('/i/') || pathname.startsWith('/2/')
    const client = x ? env.QK_X_CLIENT_ID : env.QK_GOOGLE_CLIENT_ID
    const secret = x ? env.QK_X_CLIENT_SECRET : env.QK_GOOGLE_CLIENT_SECRET
    const redirect = env.QK_ORIGIN + '/api/auth/' + (x ? 'x' : 'google') + '/callback'
    if (pathname === '/o/oauth2/v2/auth' || pathname === '/i/oauth2/authorize') {
      assert.equal(params.get('response_type'), 'code')
      assert.equal(params.get('scope'), x ? 'tweet.read users.read' : 'openid email')
      assert.equal(params.get('client_id'), client)
      assert.equal(params.get('redirect_uri'), redirect)
      assert.equal(params.get('code_challenge_method'), 'S256')
      assert((x || params.get('nonce')) && params.get('state'))
      assert(!req.url.includes(secret))
      const target = new URL(redirect)
      target.searchParams.set('state', params.get('state'))
      if (mock.cancel) {
        target.searchParams.set('error', 'access_denied')
      } else {
        const code = randomUUID()
        grants.set(code, params)
        target.searchParams.set('code', code)
      }
      res.writeHead(302, { Location: target.href })
      return res.end()
    }
    if (!['/token', '/2/oauth2/token'].includes(pathname) || req.method !== 'POST') {
      res.writeHead(404)
      return res.end()
    }
    mock.exchanges++
    let body = ''
    for await (const chunk of req) body += chunk
    const form = new URLSearchParams(body)
    const grant = grants.get(form.get('code'))
    grants.delete(form.get('code'))
    assert(grant)
    assert.equal(form.get('grant_type'), 'authorization_code')
    if (x)
      assert.equal(
        req.headers.authorization,
        'Basic ' + Buffer.from(client + ':' + secret).toString('base64'),
      )
    else {
      assert.equal(form.get('client_id'), client)
      assert.equal(form.get('client_secret'), secret)
    }
    assert.equal(form.get('redirect_uri'), redirect)
    const challenge = createHash('sha256').update(form.get('code_verifier')).digest('base64url')
    assert.equal(challenge, grant.get('code_challenge'))
    if (x) return res.end(JSON.stringify({ access_token: 'test-access' }))
    const iat = Math.floor(Date.now() / 1000)
    const payload = encoded({
      iss: issuer,
      aud: client,
      iat,
      exp: iat + 600,
      nonce: grant.get('nonce'),
      ...mock.claims,
    })
    const input = encoded({ alg: 'RS256', kid }) + '.' + payload
    const signature = sign('sha256', Buffer.from(input), privateKey)
    if (mock.invalidSignature) signature[0] ^= 1
    res.end(
      JSON.stringify({
        id_token: input + '.' + signature.toString('base64url'),
      }),
    )
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  const issuer = 'http://127.0.0.1:' + server.address().port
  // The redirect must be configured before starting the application.
  const app = createServer().listen(0, '127.0.0.1')
  await once(app, 'listening')
  const port = app.address().port
  await new Promise((resolve) => app.close(resolve))
  const env = {
    QK_TEST_AUTH_PORT: String(server.address().port),
    QK_GOOGLE_CLIENT_ID: randomUUID(),
    QK_GOOGLE_CLIENT_SECRET: randomUUID(),
    QK_X_CLIENT_ID: randomUUID(),
    QK_X_CLIENT_SECRET: randomUUID(),
    QK_ORIGIN: 'http://127.0.0.1:' + port,
    QK_RESEND_API_KEY: randomUUID(),
    QK_MAIL_FROM: 'QK++ <noreply@example.invalid>',
  }
  return Object.assign(mock, {
    env,
    port,
    issuer,
    close: () => new Promise((resolve) => server.close(resolve)),
  })
}

module.exports = { mockAuth }
