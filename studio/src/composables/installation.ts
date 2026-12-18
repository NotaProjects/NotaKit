import { onScopeDispose, ref, shallowRef } from 'vue'

interface InstallPrompt extends Event {
  prompt(): Promise<unknown>
}

export function useInstallation(notify: (message: string) => void) {
  const prompt = shallowRef<InstallPrompt>()
  const offlineStatus = ref('')
  const events = new AbortController()
  const { signal } = events

  const reminder = ref(false)
  const reminderKey = 'notakit.studio.firstSave'
  async function afterSave() {
    // 多个工作台同时保存时，只有最先写入标记的窗口可以提醒。
    try {
      await navigator.locks.request(reminderKey, () => {
        if (signal.aborted || localStorage.getItem(reminderKey)) return
        localStorage.setItem(reminderKey, '1')
        reminder.value = !!prompt.value
      })
    } catch { /* 无法保证只提醒一次时，保留手动安装入口。 */ }
  }

  async function install() {
    reminder.value = false
    const request = prompt.value
    if (!request) return
    prompt.value = undefined
    try { await request.prompt() }
    catch { notify('无法打开安装窗口，请从浏览器菜单安装') }
  }

  async function register() {
    try {
      const registration = await navigator.serviceWorker.register('./sw.js', { scope: './', updateViaCache: 'none' })
      if (signal.aborted) return
      function status() {
        if (registration.active && (registration.installing || registration.waiting)) {
          offlineStatus.value = '正在下载更新…'
        } else {
          offlineStatus.value = registration.active ? '已支持离线使用' : registration.installing ? '正在准备离线资源…' : '离线资源未就绪'
        }
      }
      function track() {
        registration.installing?.addEventListener('statechange', status, { signal })
        status()
      }
      registration.addEventListener('updatefound', track, { signal })
      navigator.serviceWorker.addEventListener('controllerchange', status, { signal })
      track()
    } catch {
      offlineStatus.value = '离线资源未就绪'
    }
  }

  if (import.meta.env.PROD && 'serviceWorker' in navigator) {
    window.addEventListener('beforeinstallprompt', event => {
      if (matchMedia('(display-mode: standalone)').matches) return
      event.preventDefault()
      prompt.value = event as InstallPrompt
    }, { signal })
    window.addEventListener('appinstalled', () => { prompt.value = undefined; reminder.value = false }, { signal })
    void register()
  }
  onScopeDispose(() => events.abort())
  return { prompt, install, offlineStatus, reminder, afterSave }
}
