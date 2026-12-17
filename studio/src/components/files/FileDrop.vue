<script setup lang="ts">
import { onMounted, onScopeDispose, ref, shallowRef } from 'vue'
import { useStudio } from '../../composables/workspace'
import type { OpenFile } from '../../composables/scoreFile'
import { openDropWindow, receiveDropFile } from '../../services/dropWindow'

const { scoreFile: { busy, opened }, notify } = useStudio()
const emit = defineEmits<{ open: [source: OpenFile] }>()
const dragging = ref(false)
const dialog = ref<HTMLDialogElement>()
const pending = shallowRef<OpenFile[]>([])
const events = new AbortController()
const { signal } = events

function available() {
  return !busy.value && !document.querySelector('dialog[open]')
}
function over(event: DragEvent) {
  if (event.defaultPrevented || !event.dataTransfer?.types.includes('Files')) return
  event.preventDefault()
  dragging.value = available()
  event.dataTransfer.dropEffect = dragging.value ? 'copy' : 'none'
}

type FileItem = DataTransferItem & { getAsFileSystemHandle?: () => Promise<FileSystemHandle | null> }
async function read(file: File, item?: FileItem): Promise<OpenFile> {
  try {
    const handle = await item?.getAsFileSystemHandle?.()
    if (handle?.kind === 'file') return { file, handle: handle as FileSystemFileHandle }
  } catch { /* 仍可使用拖入的 File */ }
  return { file }
}
async function drop(event: DragEvent) {
  dragging.value = false
  const data = event.dataTransfer
  if (event.defaultPrevented || !data?.types.includes('Files')) return
  event.preventDefault()
  if (!available()) return
  if (data.files.length !== 1) return notify('请一次拖入一份乐谱')
  const item = Array.from(data.items).find(item => item.kind === 'file')
  if (item?.webkitGetAsEntry?.()?.isDirectory) return notify('请拖入乐谱文件')

  // 拖放事件结束后 DataTransfer 会被清空，取文件和请求句柄都必须在第一次 await 之前。
  const source = read(data.files[0], item)
  if (opened.value) await openAnother(source)
  else {
    busy.value = true
    try { emit('open', await source) }
    finally { busy.value = false }
  }
}
async function openAnother(source: Promise<OpenFile>) {
  if (openDropWindow(source, notify, signal)) return
  const file = await source
  pending.value = [...pending.value, file]
  if (!dialog.value?.open) dialog.value?.showModal()
}
function retry() {
  const [file, ...remaining] = pending.value
  if (!file || !openDropWindow(Promise.resolve(file), notify, signal)) return
  pending.value = remaining
  if (!remaining.length) dialog.value?.close()
}

// 系统通常为每个文件启动一个窗口。若复用现有窗口，按拖入下一份的方式处理。
type Launch = { files: FileSystemFileHandle[] }
const queue = (window as Window & { launchQueue?: { setConsumer(callback: (launch: Launch) => void): void } }).launchQueue
async function launch({ files }: Launch) {
  for (const [index, handle] of files.entries()) {
    if (signal.aborted || handle.kind !== 'file') continue
    try {
      const file = await handle.getFile()
      if (signal.aborted) return
      const source = { file, handle }
      if (index === 0 && !opened.value && available()) emit('open', source)
      else await openAnother(Promise.resolve(source))
    } catch { notify('无法读取「' + handle.name + '」，请重新打开文件') }
  }
}

onMounted(() => {
  queue?.setConsumer(launch)
  receiveDropFile(source => {
    if (!opened.value && available()) emit('open', source)
  }, signal)
  window.addEventListener('dragover', over, { signal })
  window.addEventListener('dragleave', event => { if (!event.relatedTarget) dragging.value = false }, { signal })
  window.addEventListener('drop', drop, { signal })
})
onScopeDispose(() => {
  events.abort()
  queue?.setConsumer(() => {})
})
</script>

<template>
  <div v-if="dragging" class="drop-overlay">{{ opened ? '松开以在新窗口打开乐谱' : '松开以打开乐谱' }}</div>
  <dialog class="modal" ref="dialog" aria-label="在新窗口打开乐谱" @close="pending = []">
    <h2>在新窗口打开乐谱</h2>
    <p>浏览器拦截了新窗口。请点击重试，或允许本站打开弹窗。</p>
    <strong>{{ pending[0]?.file.name }}</strong>
    <footer>
      <button @click="dialog?.close()">取消</button>
      <button class="primary" @click="retry">在新窗口打开</button>
    </footer>
  </dialog>
</template>

<style scoped>
.drop-overlay {
  position: fixed; inset: 10px; pointer-events: none; z-index: 10000;
  display: grid; place-items: center; background: #182335ed; border: 2px dashed var(--accent); font-size: 22px;
}
.modal { width: min(440px, 94vw) }
p, strong { margin: 12px 16px; display: block; overflow-wrap: anywhere }
footer { display: flex; justify-content: end; gap: 8px; padding: 4px 16px 0 }
.primary { background: var(--active); border-color: #557ebb }
</style>
