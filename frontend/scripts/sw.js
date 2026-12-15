/* global version, integrity */
const files = Object.keys(integrity)
async function download(cache, paths) {
  for (let i = 0; i < paths.length; i += 24) {
    // Match this particular build, even if a deployment occurs halfway through
    // installation or the server returns an HTML fallback for a missing asset.
    await cache.addAll(
      paths.slice(i, i + 24).map(
        (path) =>
          new Request(path, {
            cache: 'reload',
            integrity: integrity[path],
          }),
      ),
    )
  }
}

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(version).then((cache) => download(cache, files)))
})
self.addEventListener('activate', (event) => {
  event.waitUntil(
    (async () => {
      for (const key of await caches.keys()) {
        if (key.startsWith('qkpp-') && key !== version) await caches.delete(key)
      }
      await self.clients.claim()
    })(),
  )
})

async function missing(cache) {
  const stored = new Set((await cache.keys()).map((request) => new URL(request.url).pathname))
  return files.filter((path) => !stored.has(path))
}

self.addEventListener('message', (event) => {
  const port = event.ports[0]
  if (!port || !['qkpp:check', 'qkpp:repair'].includes(event.data)) return
  event.waitUntil(
    (async () => {
      const cache = await caches.open(version)
      const absent = await missing(cache)
      if (absent.length && event.data === 'qkpp:repair') {
        await download(cache, absent)
        return (await missing(cache)).length
      }
      return absent.length
    })().then(
      (count) => port.postMessage({ count }),
      () => port.postMessage({ error: true }),
    ),
  )
})
self.addEventListener('fetch', (event) => {
  const request = event.request
  const url = new URL(request.url)
  if (request.method !== 'GET' || url.origin !== self.location.origin) return
  const path = url.pathname === '/' ? '/index.html' : url.pathname
  if (!Object.hasOwn(integrity, path)) return
  // Keep the entrypoint paired with the matching hashed chunks, even during an update.
  event.respondWith(caches.open(version).then(async (c) => (await c.match(path)) || fetch(request)))
})
