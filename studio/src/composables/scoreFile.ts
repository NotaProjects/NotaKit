import { computed, nextTick, onScopeDispose, ref, shallowRef } from 'vue'
import type { NotaEditorInstance } from '@notakit/vue'
import { download, extensions, saveTypes, suffix, type Payload, type SaveType } from '../services/files'
import { useConfirmation } from './confirmation'
import { useRecentFiles } from './recentFiles'
import { editTime, useRecovery } from './recovery'

export type OpenFile = { file: File; handle?: FileSystemFileHandle; unsaved?: boolean }

type PickerOptions = { types: { description: string; accept: Record<string, string[]> }[] }
const picker = window as Window & {
  showOpenFilePicker?: (options: PickerOptions) => Promise<FileSystemFileHandle[]>
  showSaveFilePicker?: (options: PickerOptions & { suggestedName: string }) => Promise<FileSystemFileHandle>
}

export function useScoreFile(editor: NotaEditorInstance, notify: (text: string) => void) {
  const recent = useRecentFiles(notify)
  const confirmation = useConfirmation()
  const recovery = useRecovery(notify, confirmation.ask)
  const opened = ref(false)
  const generation = ref(0)
  const busy = ref(false)
  const current = shallowRef<OpenFile & { format: SaveType }>()
  const dirty = ref(false)
  const title = computed(() => editor.ready && editor.getHeader().title || '未命名乐谱')
  const canWrite = typeof picker.showSaveFilePicker === 'function'
  const filename = computed(() => current.value?.file.name || title.value)
  let baseline = ''
  let loading = false
  let timer: number | undefined
  let modified = 0
  let recoveryId: string | undefined

  function clearRecovery() {
    if (recoveryId) recovery.remove(recoveryId)
    recoveryId = undefined
  }
  // 连续录入时合并序列化，检查保存点和自动恢复共用同一份快照。
  function check() {
    clearTimeout(timer)
    timer = undefined
    if (!opened.value || !editor.ready) return
    const snapshot = editor.getScoreJSON()
    dirty.value = snapshot !== baseline
    if (!dirty.value) clearRecovery()
    else if (modified && recovery.state.value.enabled) {
      recoveryId = recovery.save(filename.value, snapshot, modified)
    }
    modified = 0
  }
  function changed() {
    dirty.value = true
    modified = editTime()
    timer ??= window.setTimeout(check, 250)
  }
  const stop = editor.onDocumentChange(() => {
    if (!loading && opened.value) changed()
  })
  function canReplace() {
    if (busy.value) throw Error('请等待文件操作完成')
    if (dirty.value) check()
    return !dirty.value || confirmation.ask({
      title: '乐谱尚未保存',
      message: '放弃后将无法恢复对「' + filename.value + '」的修改。',
      action: '放弃修改',
    })
  }
  async function closeScore() {
    if (!await canReplace()) {
      editor.focus()
      return
    }
    editor.load('[nota view=mixed,time=4/4,key=C,paper=A4]')
    clearRecovery()
    opened.value = dirty.value = false
    current.value = undefined
    baseline = ''
    generation.value++
  }
  async function switchTo(load: () => void, options: {
    source?: OpenFile & { format: SaveType }; unsaved?: boolean; recovered?: string
  } = {}) {
    if (!await canReplace()) return false
    load()
    clearRecovery()
    opened.value = true
    // 载入本身也触发本批次的文档变更，保存状态由新文档决定。
    loading = true
    nextTick(() => { loading = false })
    current.value = options.source
    dirty.value = !!(options.unsaved || options.recovered)
    baseline = dirty.value ? '' : editor.getScoreJSON()
    recoveryId = options.recovered
    if (options.unsaved) changed()
    generation.value++
    return true
  }
  async function restore() {
    const entry = recovery.state.value.latest
    if (!entry || busy.value || opened.value) return
    busy.value = true
    const score = await recovery.read(entry.id)
    busy.value = false
    if (!score || opened.value) return
    try {
      await switchTo(() => editor.replaceScore(score), { recovered: entry.id })
    } catch { notify('无法恢复这份乐谱，已保留本机记录') }
  }
  function flushHidden() {
    if (document.hidden && modified) check()
  }
  function beforeUnload(event: BeforeUnloadEvent) {
    if (dirty.value) check()
    if (dirty.value || busy.value) {
      event.preventDefault()
      event.returnValue = true
    }
  }
  window.addEventListener('beforeunload', beforeUnload)
  document.addEventListener('visibilitychange', flushHidden)
  onScopeDispose(() => {
    stop()
    clearTimeout(timer)
    window.removeEventListener('beforeunload', beforeUnload)
    document.removeEventListener('visibilitychange', flushHidden)
  })

  async function reopen(handle: FileSystemFileHandle & { requestPermission?: (options: { mode: 'read' }) => Promise<PermissionState> }) {
    if (busy.value) return
    busy.value = true
    try {
      if (handle.requestPermission && await handle.requestPermission({ mode: 'read' }) !== 'granted') {
        notify('未获读取权限，请重新打开乐谱并授权')
        return
      }
      return { handle, file: await handle.getFile() }
    } catch (e) {
      if ((e as Error).name === 'NotFoundError') {
        recent.remove(handle)
        notify('找不到原文件，已移除这条记录。请重新选择文件')
      } else notify('无法读取文件，请重新选择文件并授权')
    } finally {
      busy.value = false
    }
  }

  async function pick(input: HTMLInputElement) {
    if (busy.value) return
    if (!picker.showOpenFilePicker) return input.click()
    busy.value = true
    try {
      const [handle] = await picker.showOpenFilePicker({
        types: [{ description: '乐谱文件', accept: { 'application/octet-stream': extensions } }],
      })
      return { handle, file: await handle.getFile() }
    } catch (e) {
      if ((e as Error).name !== 'AbortError') notify('无法打开文件，请使用「导入乐谱」')
    } finally {
      busy.value = false
      editor.focus()
    }
  }

  async function save(format: SaveType, content: Payload, snapshot: string, as: boolean) {
    if (busy.value) return false
    busy.value = true
    const source = as ? undefined : current.value
    const ext = suffix(format)
    const base = current.value?.file.name.replace(/\.[^.]+$/, '') || title.value.replace(/[\\/:*?"<>|]/g, '_')
    const suggestedName = base + ext
    try {
      if (!picker.showSaveFilePicker) {
        download(suggestedName, content)
        notify('已请求下载，请确认文件已保存')
        return true
      }
      const accept = format === 'musicxml' ? [ext, '.xml'] : [ext]
      const handle = source?.handle ?? await picker.showSaveFilePicker({
        suggestedName, types: [{ description: saveTypes[format], accept: { 'application/octet-stream': accept } }],
      })
      if (!accept.some(s => handle.name.toLowerCase().endsWith(s))) throw Error('请使用 ' + ext + ' 扩展名')
      if (source?.handle) {
        const latest = await handle.getFile()
        if (source.file.lastModified !== latest.lastModified || source.file.size !== latest.size) {
          throw Error('磁盘上的文件已更改，请另存为新文件')
        }
      }
      const writer = await handle.createWritable()
      try {
        await writer.write(typeof content === 'string' ? content : new Uint8Array(content))
        await writer.close()
      } catch (e) {
        await writer.abort().catch(() => {})
        throw e
      }
      current.value = { handle, file: await handle.getFile(), format }
      recent.remember(handle)
      baseline = snapshot
      check()
      return true
    } catch (e) {
      if ((e as Error).name === 'AbortError') return false
      if (e instanceof DOMException) throw Error('无法写入文件，请检查权限或另存为')
      throw e
    } finally {
      busy.value = false
      editor.focus()
    }
  }
  return { confirmation, opened, closeScore, recent, reopen, recovery, restore, generation, busy, title, filename, dirty, current, switchTo, pick, save, canWrite }
}
