/* global version, files */
self.addEventListener('install', (event) => {
  event.waitUntil(
    (async () => {
      const cache = await caches.open(version)
      for (let i = 0; i < files.length; i += 24) {
        await cache.addAll(
          files.slice(i, i + 24).map((path) => new Request(path, { cache: 'reload' })),
        )
      }
    })(),
  )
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
self.addEventListener('fetch', (event) => {
  const request = event.request
  const url = new URL(request.url)
  if (request.method !== 'GET' || url.origin !== self.location.origin) return
  const path = url.pathname === '/' ? '/index.html' : url.pathname
  if (!files.includes(path)) return
  // Keep the entrypoint paired with the matching hashed chunks, even during an update.
  event.respondWith(caches.open(version).then(async (c) => (await c.match(path)) || fetch(request)))
})
