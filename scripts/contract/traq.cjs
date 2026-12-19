// Local OpenID provider shared by contract and browser tests. Create a
// different signing key, client secret and subject for each isolated run.
const assert = require('node:assert/strict')
const { createHash, generateKeyPairSync, randomUUID, sign } = require('node:crypto')
const { once } = require('node:events')
const { createServer } = require('node:http')

async function mockTraq() {
  const { privateKey, publicKey } = generateKeyPairSync('ec', { namedCurve: 'P-256' })
  const kid = randomUUID()
  const key = { ...publicKey.export({ format: 'jwk' }), kid }
  const encoded = (value) => Buffer.from(JSON.stringify(value)).toString('base64url')
  const grants = new Map()
  const mock = {
    claims: { sub: randomUUID(), preferred_username: 'First1' },
    iconRequests: [],
    // Three pixels (red, blue, red). A centered square crop is entirely blue.
    icon: Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAMAAAABCAIAAACUgoPjAAAAEUlEQVR4nGP4z8DAwPAfSAIAD/oC/tWJiB4AAAAASUVORK5CYII=', 'base64'),
    cancel: false,
    exchanges: 0,
  }
  const server = createServer(async (req, res) => {
    const { pathname, searchParams: params } = new URL(req.url, issuer)
    res.setHeader('Content-Type', 'application/json')
    if (pathname === '/api/v3/jwks') return res.end(JSON.stringify({ keys: [key] }))
    if (pathname.startsWith('/api/v3/public/icon/')) {
      assert.equal(req.method, 'GET')
      assert(!req.headers.authorization && !req.headers.cookie)
      mock.iconRequests.push(req.url)
      if (!mock.icon) return res.writeHead(404).end()
      res.setHeader('Content-Type', 'image/png')
      return res.end(mock.icon)
    }
    if (pathname === '/api/v3/oauth2/authorize') {
      assert.equal(params.get('response_type'), 'code')
      assert.equal(params.get('scope'), 'openid')
      assert.equal(params.get('client_id'), env.QK_TRAQ_CLIENT_ID)
      assert.equal(params.get('redirect_uri'), env.QK_TRAQ_REDIRECT_URI)
      assert.equal(params.get('code_challenge_method'), 'S256')
      assert(params.get('nonce') && params.get('state'))
      assert(!req.url.includes(env.QK_TRAQ_CLIENT_SECRET))
      const target = new URL(env.QK_TRAQ_REDIRECT_URI)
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
    if (pathname !== '/api/v3/oauth2/token' || req.method !== 'POST') {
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
    assert.equal(form.get('client_id'), env.QK_TRAQ_CLIENT_ID)
    assert.equal(form.get('client_secret'), env.QK_TRAQ_CLIENT_SECRET)
    assert.equal(form.get('redirect_uri'), env.QK_TRAQ_REDIRECT_URI)
    const challenge = createHash('sha256').update(form.get('code_verifier')).digest('base64url')
    assert.equal(challenge, grant.get('code_challenge'))
    const iat = Math.floor(Date.now() / 1000)
    const payload = encoded({
      iss: issuer, aud: env.QK_TRAQ_CLIENT_ID, iat, exp: iat + 600,
      nonce: grant.get('nonce'), ...mock.claims,
    })
    const input = encoded({ alg: 'ES256', kid }) + '.' + payload
    const signature = sign('sha256', Buffer.from(input), {
      key: privateKey, dsaEncoding: 'ieee-p1363',
    })
    if (mock.invalidSignature) signature[0] ^= 1
    res.end(JSON.stringify({ id_token: input + '.' + signature.toString('base64url') }))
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
    QK_TEST_TRAQ_PORT: String(server.address().port),
    QK_TRAQ_CLIENT_ID: randomUUID(),
    QK_TRAQ_CLIENT_SECRET: randomUUID(),
    QK_TRAQ_REDIRECT_URI: 'http://127.0.0.1:' + port + '/api/auth/traq/callback',
  }
  return Object.assign(mock, {
    env, port, issuer,
    close: () => new Promise((resolve) => server.close(resolve)),
  })
}

module.exports = { mockTraq }
