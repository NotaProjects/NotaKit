import { onScopeDispose, shallowRef } from 'vue'
import type { Ask } from './confirmation'

interface State { enabled: boolean; latest?: { id: string; title: string }; modified: number }
type Change = (state: State, store: IDBObjectStore) => State | void

const initial: State = { enabled: true, modified: 0 }
export const editTime = () => performance.timeOrigin + performance.now()

// 所有窗口共享一个恢复位置。欢迎页只读摘要，点击恢复才取整份 NotaScore。
export function useRecovery(notify: (text: string) => void, ask: Ask) {
  const name = 'notakit.studio.recovery'
  const state = shallowRef(initial)
  const channel = typeof BroadcastChannel === 'function' ? new BroadcastChannel(name) : undefined
  const connection = new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open(name, 1)
    request.onupgradeneeded = () => request.result.createObjectStore('recovery')
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
  let failed = false
  async function access(change?: Change) {
    try {
      const db = await connection
      await new Promise<void>((resolve, reject) => {
        // 检查和写入在同一事务内，较早的编辑或保存不能覆盖其他窗口的新修改。
        const tx = db.transaction('recovery', change ? 'readwrite' : 'readonly')
        const store = tx.objectStore('recovery')
        const request = store.get('state')
        let next: State | void
        request.onsuccess = () => {
          next = change?.(request.result ?? initial, store)
          if (next) store.put(next, 'state')
        }
        tx.oncomplete = () => {
          state.value = next ?? request.result ?? initial
          if (next) channel?.postMessage('changed')
          resolve()
        }
        tx.onabort = () => reject(tx.error)
      })
      failed = false
      return true
    } catch {
      if (!failed) notify('自动恢复不可用，请检查本机存储空间和权限，及时保存到文件')
      failed = true
      return false
    }
  }

  function save(title: string, score: string, modified: number) {
    const id = crypto.getRandomValues(new Uint32Array(3)).join('-')
    void access((current, store) => {
      if (!current.enabled || current.modified > modified) return
      store.put(score, 'score')
      return { enabled: true, modified, latest: { id, title } }
    })
    return id
  }
  function remove(id: string) {
    return access((current, store) => {
      if (current.latest?.id !== id) return
      store.delete('score')
      return { enabled: true, modified: current.modified }
    })
  }
  async function read(id: string) {
    let request: IDBRequest<string> | undefined
    const ok = await access((current, store) => {
      if (current.latest?.id === id) request = store.get('score')
    })
    if (!ok) return
    if (!request?.result) notify('恢复记录已变化，请重新选择')
    return request?.result
  }
  async function setEnabled(enabled: boolean) {
    if (!enabled && !await ask({
      title: '关闭自动恢复？',
      message: '这会清除本机的恢复记录，并关闭所有 Studio 窗口的自动恢复。磁盘上的乐谱不受影响。',
      action: '关闭并清除',
    })) return
    void access((current, store) => {
      if (current.enabled === enabled) return
      store.delete('score')
      return { enabled, modified: editTime() }
    })
  }
  const refresh = () => { void access() }
  refresh()
  channel?.addEventListener('message', refresh)
  window.addEventListener('focus', refresh)
  onScopeDispose(() => {
    window.removeEventListener('focus', refresh)
    channel?.close()
    connection.then(db => db.close(), () => {})
  })
  return { state, save, read, remove, setEnabled }
}
