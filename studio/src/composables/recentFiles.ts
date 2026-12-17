import { onScopeDispose, shallowRef } from 'vue'

type Handle = FileSystemFileHandle

// 整个列表只有文件句柄，顺序即使用顺序。启动时不读取文件或请求权限。
async function connect() {
  return new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open('notakit.studio', 1)
    request.onupgradeneeded = () => request.result.createObjectStore('recent')
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
}

function read(db: IDBDatabase) {
  return new Promise<Handle[]>((resolve, reject) => {
    const request = db.transaction('recent').objectStore('recent').get('files')
    request.onsuccess = () => resolve(request.result ?? [])
    request.onerror = () => reject(request.error)
  })
}

function write(db: IDBDatabase, files: Handle[]) {
  return new Promise<void>((resolve, reject) => {
    const tx = db.transaction('recent', 'readwrite')
    const store = tx.objectStore('recent')
    if (files.length) store.put(files, 'files')
    else store.delete('files')
    tx.oncomplete = () => resolve()
    tx.onabort = () => reject(tx.error)
  })
}

export function useRecentFiles(notify: (message: string) => void) {
  const files = shallowRef<Handle[]>([])
  const supported = 'showOpenFilePicker' in window && typeof window.showOpenFilePicker === 'function' && 'indexedDB' in window
  let queue = Promise.resolve()
  function update(change?: (list: Handle[]) => Promise<Handle[]>) {
    if (!supported) return
    queue = queue.then(async () => {
      const db = await connect()
      try {
        const list = await read(db)
        const next = change ? await change(list) : list
        if (change) await write(db, next)
        files.value = next
      } finally { db.close() }
    }).catch(() => {
      if (change) notify('无法更新最近打开记录，请检查浏览器的存储权限')
    })
    return queue
  }

  // 同名文件可能来自不同目录。同一文件重新选择后也可能得到新句柄。
  async function without(list: Handle[], handle: Handle) {
    const matches = await Promise.all(list.map(item => item.isSameEntry(handle)))
    return list.filter((_, i) => !matches[i])
  }
  const remember = (handle: Handle) => update(async list => [handle, ...await without(list, handle)].slice(0, 8))
  const remove = (handle: Handle) => update(list => without(list, handle))
  const clear = () => update(async () => [])
  const refresh = () => update()
  refresh()
  window.addEventListener('focus', refresh)
  onScopeDispose(() => window.removeEventListener('focus', refresh))
  return { supported, files, remember, remove, clear }
}
