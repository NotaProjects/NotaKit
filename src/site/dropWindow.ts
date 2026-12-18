export type OpenFile = { file: File; handle?: FileSystemFileHandle; unsaved?: boolean }

const readyMessage = 'nota-studio:ready'
const openMessage = 'nota-studio:open'

// 在 drop 或点击事件中同步申请窗口。等新窗口的引擎就绪后才传文件，地址里不放文件信息。
export function openDropWindow(source: Promise<OpenFile>, notify: (message: string) => void, signal: AbortSignal, studio = location.href) {
  const url = new URL(studio, location.href)
  url.hash = 'open-file'
  const child = window.open(url, '_blank', `popup,width=${innerWidth},height=${innerHeight}`)
  if (!child) return false

  const timer = window.setTimeout(() => {
    window.removeEventListener('message', send)
    if (!signal.aborted && !child.closed) notify('新窗口未能接收乐谱，请重试')
  }, 30000)
  const send = async (event: MessageEvent) => {
    if (event.origin !== location.origin || event.source !== child || event.data !== readyMessage) return
    window.removeEventListener('message', send)
    clearTimeout(timer)
    const { file, handle, unsaved } = await source
    if (signal.aborted || child.closed) return
    try {
      child.postMessage({ type: openMessage, file, handle, unsaved }, location.origin)
    } catch {
      // 浏览器无法跨窗口传递句柄时仍可打开文件，保存时需另选位置。
      child.postMessage({ type: openMessage, file, unsaved }, location.origin)
    }
  }
  window.addEventListener('message', send, { signal })
  return true
}

export function receiveDropFile(load: (source: OpenFile) => void, signal: AbortSignal) {
  if (location.hash !== '#open-file') return
  history.replaceState(history.state, '', location.pathname + location.search)
  const sender: Window | null = window.opener
  window.opener = null
  if (!sender) return
  function receive(event: MessageEvent) {
    if (event.origin !== location.origin || event.source !== sender || event.data?.type !== openMessage) return
    window.removeEventListener('message', receive)
    const { file, handle, unsaved } = event.data
    if (file instanceof File) load({ file, handle, unsaved })
  }
  window.addEventListener('message', receive, { signal })
  sender.postMessage(readyMessage, location.origin)
}
