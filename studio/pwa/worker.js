// 构建时注入本版资源清单 assets 和版本标识 revision。缓存按部署路径隔离。
const base = self.registration.scope
const prefix = 'nota-studio:' + base + ':'
const cacheName = prefix + revision
const urls = new Set(assets.map(path => new URL(path, base).href))
const optional = new Set(sounds.map(path => new URL(path, base).href))
const index = base + 'index.html'
const bundles = new URL('../assets/', base).href

self.addEventListener('install', event => {
  event.waitUntil((async () => {
    const cache = await caches.open(cacheName)
    const requests = [...urls].map(url => new Request(url, { cache: url.startsWith(base) ? 'reload' : 'default' }))
    await cache.addAll(requests)
    // 整套资源写入成功才允许接管，失败时仍由旧版提供离线服务。
    await self.skipWaiting()
  })())
})

self.addEventListener('activate', event => {
  event.waitUntil(self.clients.claim())
})

// 其他窗口仍可能按需加载旧版的转换器和音色。最后一个旧窗口退出后，下次启动再清理。
async function prune(event) {
  const old = (await caches.keys()).filter(key => key.startsWith(prefix) && key !== cacheName)
  if (!old.length) return
  const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true })
  if (windows.some(client => client.url.startsWith(base) && client.id !== event.replacesClientId && client.id !== event.resultingClientId)) return
  if (self.registration.installing || self.registration.waiting || self.registration.active?.state !== 'activated') return
  await Promise.all(old.map(key => caches.delete(key)))
}

async function previousAsset(request) {
  for (const key of await caches.keys()) {
    if (!key.startsWith(prefix) || key === cacheName) continue
    const response = await caches.match(request, { cacheName: key })
    if (response) return response
  }
  return fetch(request)
}

self.addEventListener('fetch', event => {
  const { request } = event
  if (request.method !== 'GET') return
  const url = new URL(request.url)
  const page = url.origin + url.pathname
  const navigation = request.mode === 'navigate' && (page === base || page === index)
  if (navigation) event.waitUntil(prune(event))
  const key = navigation ? index : url.href
  if (urls.has(key)) {
    event.respondWith(caches.match(key, { cacheName }).then(response => response || fetch(request)))
  } else if (optional.has(key)) {
    event.respondWith((async () => {
      const cache = await caches.open(cacheName)
      const hit = await cache.match(key)
      if (hit) return hit
      const response = await previousAsset(request)
      if (response.ok) await cache.put(key, response.clone()).catch(() => {})
      return response
    })())
  } else if (url.href.startsWith(bundles)) {
    event.respondWith(previousAsset(request))
  }
})
