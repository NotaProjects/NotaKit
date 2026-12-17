// 构建时注入本版资源清单 assets 和版本标识 revision。缓存按部署路径隔离。
const base = self.registration.scope
const prefix = 'nota-studio:' + base + ':'
const cacheName = prefix + revision
const urls = new Set(assets.map(path => new URL(path, base).href))
const index = base + 'index.html'

self.addEventListener('install', event => {
  event.waitUntil((async () => {
    const cache = await caches.open(cacheName)
    const requests = [...urls].map(url => new Request(url, { cache: url.startsWith(base) ? 'reload' : 'default' }))
    await cache.addAll(requests)
  })())
})

// 保持默认的等待阶段，让所有正在制谱的窗口继续使用同一版 JS、WASM 和字体。
self.addEventListener('activate', event => {
  event.waitUntil((async () => {
    const old = (await caches.keys()).filter(key => key.startsWith(prefix) && key !== cacheName)
    await Promise.all(old.map(key => caches.delete(key)))
    await self.clients.claim()
  })())
})

self.addEventListener('fetch', event => {
  const { request } = event
  if (request.method !== 'GET') return
  const url = new URL(request.url)
  const page = url.origin + url.pathname
  const key = request.mode === 'navigate' && (page === base || page === index) ? index : url.href
  if (!urls.has(key)) return
  event.respondWith(caches.match(key, { cacheName }).then(response => response || fetch(request)))
})
