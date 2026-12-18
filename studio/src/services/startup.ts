// 只有正在启动的窗口可以切换版本，已经挂载的工作台不因其他窗口更新而刷新。
export async function updateBeforeStart(label: HTMLElement): Promise<boolean> {
  if (!import.meta.env.PROD || !navigator.onLine || !('serviceWorker' in navigator)) return false
  const service = navigator.serviceWorker
  const previous = service.controller
  if (!previous || previous.scriptURL !== new URL('./sw.js', location.href).href) return false

  const events = new AbortController()
  const { signal } = events
  return new Promise<boolean>(resolve => {
    // 检查超时就沿用缓存。已发现新版本时给引擎、音色等资源留出下载时间。
    let timer = window.setTimeout(() => finish(false), 3500)
    function finish(reload: boolean) {
      window.clearTimeout(timer)
      events.abort()
      resolve(reload)
    }
    service.addEventListener('controllerchange', () => finish(!!service.controller), { signal })
    async function check() {
      const registration = await service.getRegistration()
      if (!registration || signal.aborted) return finish(false)
      if (!registration.installing && !registration.waiting) await registration.update()
      if (signal.aborted) return
      if (service.controller !== previous) return finish(!!service.controller)
      const next = registration.installing ?? registration.waiting ?? registration.active
      if (!next || next === previous || next.state === 'redundant') return finish(false)
      label.textContent = '正在更新…'
      window.clearTimeout(timer)
      timer = window.setTimeout(() => finish(false), 20000)
      next.addEventListener('statechange', () => {
        if (next.state === 'redundant') finish(false)
      }, { signal })
    }
    void check().catch(() => finish(false))
  })
}
