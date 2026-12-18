<script setup lang="ts">
import { computed, nextTick, onMounted, ref, useTemplateRef } from 'vue'
import { Copy, Download, FileImage, FolderOpen, X } from '@lucide/vue'
import { type TransferFormat, describe, exportFile, importFile, labels, toScript } from './formats'
import { parseSource } from '@notakit/vue'

const props = defineProps<{
  action: 'share' | 'open'
  hideHeader: boolean
  source: string
  name: string
  importScript: (name: string, script: string) => void
  restoreDraft: (name: string, data: string) => void
}>()
const hiddenHeader = computed(() => {
  const score = parseSource(props.source).snapshot.score
  return (props.hideHeader || score.print.hide.includes('header')) &&
    !!(score.title || score.subtitle || score.lyricist || score.composer || score.arranger || score.credit)
})
const emit = defineEmits<{ close: []; opened: []; svg: []; copied: [] }>()
const dialog = useTemplateRef('dialog')
const file = useTemplateRef('file')
const field = useTemplateRef('field')
const text = ref('')
const error = ref('')
const fallback = ref(false)
const dragging = ref(false)
onMounted(() => dialog.value!.showModal())

async function copy() {
  try {
    await navigator.clipboard.writeText(props.source)
    emit('copied')
    dialog.value?.close()
  } catch {
    fallback.value = true
    await nextTick()
    field.value?.select()
  }
}
function open(script: string, title?: string) {
  try {
    if (!script.trim()) throw Error('乐谱内容为空。')
    const score = parseSource(script).snapshot.score
    const visibleTitle = !score.print.hide.includes('header') && score.title?.trim()
    props.importScript(title || visibleTitle || '导入的乐谱', script)
    dialog.value!.close()
    emit('opened')
  } catch (e) {
    error.value = (e as Error).message
  }
}
const format = ref<TransferFormat | 'nota'>(props.action === 'open' ? 'nota' : 'musicxml')
const warnings = ref<string[]>([])
const confirm = ref<(() => void) | null>(null)
let revision = 0
function reset() {
  revision++
  error.value = ''
  warnings.value = []
  confirm.value = null
}
function failure(e: unknown) {
  error.value = e instanceof Error ? e.message : String(e)
}
function proceed(action: () => void) {
  if (warnings.value.length) confirm.value = action
  else action()
}
async function load(kind: TransferFormat | 'nota', input: string | File) {
  reset()
  const current = revision
  const title = typeof input === 'string' ? undefined : input.name.replace(/\.[^.]+$/, '')
  try {
    if (kind === 'fanqieProject' && typeof input !== 'string') {
      const data = await input.text()
      if (current !== revision || !dialog.value?.open) return
      const json = JSON.parse(data)
      if (json?.score && json.ids !== undefined && json.version !== undefined) {
        props.restoreDraft(title || '草稿', data)
        dialog.value.close()
        emit('opened')
        return
      }
    }
    if (kind === 'nota') {
      const script = typeof input === 'string' ? input : await input.text()
      if (current === revision && dialog.value?.open) open(script, title)
      return
    }
    const result = await importFile(kind, typeof input === 'string' ? input : new Uint8Array(await input.arrayBuffer()))
    if (current !== revision || !dialog.value?.open) return
    warnings.value = result.warnings.map(describe)
    if (!result.ok) { error.value = result.errors.map(describe).join('\n'); return }
    const script = await toScript(result.data)
    if (current !== revision || !dialog.value?.open) return
    proceed(() => open(script, title))
  } catch (e) { if (current === revision) failure(e) }
}
function download(ext: string, data: string | Uint8Array) {
  const link = document.createElement('a')
  const content = typeof data === 'string' ? data : new Uint8Array(data)
  link.href = URL.createObjectURL(new Blob([content], { type: ext === 'nota' ? 'text/plain;charset=utf-8' : '' }))
  link.download = props.name + '.' + ext
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 1000)
  dialog.value?.close()
}
async function save() {
  reset()
  const current = revision
  const kind = format.value
  if (kind === 'nota') return
  try {
    const result = await exportFile(kind, props.source)
    if (current !== revision || !dialog.value?.open) return
    warnings.value = result.warnings.map(describe)
    if (!result.ok) { error.value = result.errors.map(describe).join('\n'); return }
    const ext = kind === 'fanqie' ? 'txt' : kind === 'fanqieProject' ? 'json' : kind
    proceed(() => download(ext, result.data))
  } catch (e) { if (current === revision) failure(e) }
}
async function read(files?: FileList | File[] | null) {
  dragging.value = false
  if (!files?.length) return
  reset()
  const [item, ...extra] = Array.from(files)
  file.value!.value = ''
  const ext = item.name.split('.').pop()?.toLowerCase()
  const kind = ext === 'xml' ? 'musicxml' : ext === 'txt' ? 'fanqie' : ext === 'json' ? 'fanqieProject' : ext
  if (extra.length || !kind || (kind !== 'nota' && !Object.hasOwn(labels, kind))) {
    error.value = '请一次选择一个支持的乐谱文件。'
    return
  }
  await load(kind as TransferFormat | 'nota', item)
}
defineExpose({ read })
</script>

<template>
  <dialog ref="dialog" aria-labelledby="transfer-title" @close="emit('close')">
    <header>
      <h2 id="transfer-title">{{ action === 'share' ? '分享与导出' : '打开乐谱' }}</h2>
      <button aria-label="关闭" @click="dialog?.close()"><X /></button>
    </header>
    <template v-if="action === 'share'">
      <p v-if="hiddenHeader">谱头已隐藏，但 NotaScript 和 .nota 文件仍包含标题或署名，转换格式也可能保留这些信息。只分享可见谱面请导出 SVG。</p>
      <p v-else>对方可在 Playground 的「打开乐谱」里粘贴谱码或打开文件。</p>
      <button class="row" @click="copy"><Copy /><span>复制 NotaScript<small>把当前谱码发到聊天或文档里</small></span></button>
      <template v-if="fallback">
        <label for="manual-copy">无法访问剪贴板，请手动复制</label>
        <textarea id="manual-copy" ref="field" readonly :value="source" />
      </template>
      <button class="row" @click="download('nota', source)">
        <Download /><span>下载乐谱文件<small class="filename"><span :title="name">{{ name }}</span>.nota · 可继续编辑</small></span>
      </button>
      <button class="row" @click="emit('svg'); dialog?.close()">
        <FileImage /><span>导出 SVG<small>保存当前谱面，插入试卷或课件</small></span>
      </button>
      <div class="formats">
        <select v-model="format" aria-label="导出格式" @change="reset">
          <option v-for="(label, key) in labels" :key="key" :value="key">{{ label }}</option>
        </select>
        <button class="apply" @click="save">转换并下载</button>
      </div>
    </template>
    <template v-else>
      <p>打开后会替换当前乐谱。要保留修改，请先下载乐谱文件。</p>
      <button class="drop" :class="{ dragging }" @click="file?.click()"
        @dragover.prevent="dragging = true" @dragleave="dragging = false" @drop.stop.prevent="read($event.dataTransfer?.files)">
        <FolderOpen />选择或拖入乐谱文件
      </button>
      <input type="file" hidden accept=".nota,.abc,.txt,.fanqie,.json,.musicxml,.xml,.mxl,.jpwabc" ref="file" @change="read(file?.files)" />
      <small>.nota、JSON 草稿、MusicXML / MXL、ABC、番茄简谱 (.txt / .json)、JP-Word (.jpwabc)</small>
      <div class="formats">
        <label for="paste-script">或粘贴 {{ format === 'nota' ? 'NotaScript' : labels[format] }}</label>
        <select v-model="format" aria-label="粘贴格式" @change="reset">
          <option value="nota">NotaScript</option>
          <option v-for="key in (['abc', 'fanqie', 'jpwabc', 'musicxml'] as const)" :key="key" :value="key">{{ labels[key] }}</option>
        </select>
      </div>
      <textarea id="paste-script" v-model="text" :placeholder="format === 'nota' ? 'C4 D4 E4 F4 | G4/2 G4/2' : labels[format]" spellcheck="false" @input="reset" />
      <button class="apply" :disabled="!text.trim()" @click="load(format, text)">打开谱码</button>
    </template>
    <section v-if="warnings.length" role="status">
      <strong>转换警告</strong>
      <ul><li v-for="item in warnings" :key="item">{{ item }}</li></ul>
      <button v-if="confirm" class="apply" @click="confirm()">{{ action === 'open' ? '继续导入' : '继续下载' }}</button>
    </section>
    <p v-if="error" role="alert">{{ error }}</p>
  </dialog>
</template>

<style scoped>
dialog { box-sizing: border-box; width: min(440px, 94vw); max-height: 88dvh; padding: 22px; color: var(--ink); border: 0; border-radius: 12px; }
dialog::backdrop { background: #10182850; }
header, button { display: flex; align-items: center; gap: 14px; }
header { justify-content: space-between; }
h2 { font-size: 21px; margin: 0; }
button { font: 600 15px system-ui; background: transparent; border: 0; padding: 6px; cursor: pointer; color: inherit; border-radius: 6px; }
button:hover { background: #f5f7fb; color: var(--blue); }
svg { width: 20px; height: 20px; flex: none; pointer-events: none; }
p, small { font: 400 14px/1.6 system-ui; color: var(--nk-muted); margin: 8px 0 18px; overflow-wrap: anywhere; }
small { display: block; margin: 3px 0 0; font-size: 13px; }
.row { width: 100%; text-align: left; padding: 14px 8px; border-top: 1px solid var(--nk-line); border-radius: 0; }
.row > span { min-width: 0; }
.filename { display: flex; white-space: nowrap; }
.filename span { overflow: hidden; text-overflow: ellipsis; }
.row svg, .drop { color: var(--blue); }
.drop { border: 1px dashed #9aafd1; width: 100%; justify-content: center; padding: 28px 0; background: #f5f7fb; }
.dragging { background: #e1ecff; border-color: var(--blue); }
label { display: block; font-size: 14px; margin: 18px 0 8px; }
textarea { box-sizing: border-box; width: 100%; min-height: 100px; padding: 12px; border: 1px solid var(--nk-line); border-radius: 6px; resize: vertical; font: 16px/1.5 monospace; }
.apply { margin: 12px 0 0 auto; color: white; background: var(--blue); padding: 9px 16px; }
.apply:enabled:hover { background: #1549ac; color: white; }
.apply:disabled { opacity: .5; cursor: default; }
.formats { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin: 12px 0; }
.formats > * { margin: 0; }
select { font: inherit; padding: 7px; border: 1px solid var(--nk-line); border-radius: 6px; }
section { background: #fff7e6; color: #764406; padding: 12px; margin-top: 12px; font-size: 14px; overflow-wrap: anywhere; }
section ul { padding-left: 18px; }
[role=alert] { color: var(--nk-danger); }
</style>
