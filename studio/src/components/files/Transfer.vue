<script setup lang="ts">
import { nextTick, onMounted, onScopeDispose, ref, shallowRef } from 'vue'
import { Copy, Download, FolderOpen, Save } from '@lucide/vue'
import { shortcuts } from '@notakit/vue'
import { useStudio } from '../../composables/workspace'
import { download, extensions, audioTypes, fileTypes, saveTypes, suffix, prepareExport, prepareImport, prepareScript, type FileType, type SaveType } from '../../services/files'
import AudioExport from './AudioExport.vue'
import type { OpenFile } from '../../composables/scoreFile'

const { editor, scoreFile, title, view, notify } = useStudio()
const emit = defineEmits<{ close: []; reveal: []; saved: [] }>()
const props = defineProps<{ operation: string; picked?: OpenFile }>()
const input = ref<HTMLInputElement>()
const script = ref('')
const manualCopy = ref<HTMLTextAreaElement>()
const fallback = ref<string>()
const importing = props.operation === '打开乐谱' || props.operation === '导入乐谱'
const direct = props.operation === '保存乐谱'
const saving = direct || props.operation === '另存为'
const audio = props.operation === '导出音频'
const kind = ref<FileType>(saving ? scoreFile.current.value?.format ?? 'score' : audio ? 'mp3' : 'musicxml')
const svgPage = ref(0)
const busy = ref(false)
const rendering = ref(false)
const error = ref('')
const warnings = ref<string[]>([])
type Action = () => void | boolean | Promise<boolean>
const confirm = shallowRef<Action>()
let disposed = false
onScopeDispose(() => { disposed = true })
onMounted(() => { if (props.picked || direct) transfer(props.picked?.file) })
function reset() {
  fallback.value = undefined
  confirm.value = undefined
  warnings.value = []
  error.value = ''
}
async function finish(action: Action) {
  busy.value = true
  try {
    const result = await action()
    if (disposed) return
    if (saving && result && scoreFile.canWrite) emit('saved')
    if (result !== false || direct) emit('close')
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
    if (direct && !disposed) emit('reveal')
  }
  finally { busy.value = false }
}
function importScript(event?: KeyboardEvent) {
  if (event) {
    if (event.isComposing || !(event.ctrlKey || event.metaKey)) return
    event.preventDefault()
  }
  if (busy.value || !script.value.trim()) return
  reset()
  finish(() => {
    const load = prepareScript(script.value, editor)
    return scoreFile.switchTo(load, { unsaved: true })
  })
}
function copyScript() {
  reset()
  finish(async () => {
    const text = editor.getSource()
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      fallback.value = text
      await nextTick()
      manualCopy.value?.focus()
      manualCopy.value?.select()
      return false
    }
    if (!disposed) notify('已复制 NotaScript')
    return true
  })
}
async function transfer(file?: File) {
  if (busy.value || (importing && !file)) return
  reset()
  busy.value = true
  try {
    let action: Action
    if (file) {
      const result = await prepareImport(file, editor)
      // 导入和有转换损失的来源需另存，避免直接覆盖原谱。
      const source = props.picked && result.format ? {
        file, format: result.format, handle: result.warnings.length ? undefined : props.picked.handle,
      } : undefined
      warnings.value = result.warnings
      action = async () => {
        const switched = await scoreFile.switchTo(result.finish, { source, unsaved: props.picked?.unsaved })
        if (switched && props.picked?.handle) scoreFile.recent.remember(props.picked.handle)
        return switched || !!props.picked
      }
    } else {
      const format = kind.value
      if (format === 'mp3' || format === 'wav') return
      const snapshot = saving ? editor.getScoreJSON() : ''
      const page = format === 'svg' ? svgPage.value : 0
      const result = await prepareExport(format, editor, () => page ? view.value!.exportPageSvg(page) : view.value!.exportSvg())
      warnings.value = result.warnings
      action = saving ? () => scoreFile.save(format as SaveType, result.data, snapshot, !direct) :
        () => download(title.value + (page ? '-第' + page + '页' : '') + suffix(format), result.data)
    }
    if (disposed) return
    if (warnings.value.length) {
      confirm.value = action
      if (direct) emit('reveal')
    }
    else await finish(action)
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
    if (direct && !disposed) emit('reveal')
  }
  finally {
    busy.value = false
    if (input.value) input.value.value = ''
  }
}
</script>

<template>
  <section class="modal-body files">
    <template v-if="direct">
      <strong>{{ scoreFile.current.value?.file.name }}</strong>
      <small v-if="busy">正在保存…</small>
    </template>
    <template v-else-if="picked">
      <strong>{{ picked.file.name }}</strong>
      <small v-if="busy">正在读取乐谱…</small>
    </template>
    <template v-else-if="importing">
      <input ref="input" type="file" hidden :accept="extensions.join(',')" @change="transfer(input?.files?.[0])" />
      <button class="drop" :disabled="busy" @click="input?.click()" @dragover.prevent @drop.prevent="transfer($event.dataTransfer?.files[0])">
        <FolderOpen />选择或拖入文件
      </button>
      <small>支持 MusicXML、MXL、ABC、番茄简谱、JP-Word、NotaScript 和 NotaScore。</small>
      <div class="script">
        <div class="script-heading">
          <label for="import-script">或粘贴 NotaScript</label>
          <small>{{ shortcuts.apply }} 导入</small>
        </div>
        <textarea id="import-script" v-model="script" autofocus spellcheck="false" autocapitalize="off" :readonly="busy"
          placeholder="C4 D4 E4 F4 | G4/2 G4/2" @input="reset" @keydown.enter="importScript" />
      </div>
    </template>
    <template v-else>
      <label>文件格式
        <select v-model="kind" :disabled="busy || rendering" @change="reset">
          <option v-for="(label, key) in (saving ? saveTypes : audio ? audioTypes : fileTypes)" :key="key" :value="key">{{ label }}</option>
        </select>
      </label>
      <AudioExport v-if="kind === 'mp3' || kind === 'wav'" :format="kind" @busy="rendering = $event" @close="emit('close')" />
      <small v-else-if="kind === 'score'">包含乐谱和页面设置。</small>
      <template v-else-if="kind === 'svg'">
        <label v-if="view && view.pageCount > 1">导出范围
          <select v-model="svgPage" :disabled="busy">
            <option :value="0">全部页面（长图）</option>
            <option v-for="n in view.pageCount" :key="n" :value="n">第 {{ n }} 页</option>
          </select>
        </label>
        <small>按当前排版导出，不含光标、选区和编辑标记。</small>
      </template>
      <template v-else-if="kind === 'nota'">
        <div v-if="fallback !== undefined" class="script">
          <label for="copy-script">无法访问剪贴板，请按 {{ shortcuts.command('C') }} 复制</label>
          <textarea id="copy-script" ref="manualCopy" readonly spellcheck="false" :value="fallback" />
        </div>
      </template>
      <small v-else>用于其他制谱软件。若有内容无法保留，写入前将显示转换警告。</small>
    </template>
    <div v-if="warnings.length" class="warnings">
      <strong>转换警告</strong>
      <ul><li v-for="(w,i) in warnings" :key="i">{{ w }}</li></ul>
    </div>
    <div v-if="error" role="alert">{{ error }}</div>
    <footer v-if="kind !== 'mp3' && kind !== 'wav'">
      <small v-if="operation === '导入乐谱'">导入后需另存为新文件</small>
      <button @click="emit('close')">取消</button>
      <button v-if="confirm" class="primary" :disabled="busy" @click="finish(confirm)">{{ importing ? '继续导入' : saving ? '继续保存' : '继续导出' }}</button>
      <button v-else-if="operation === '导入乐谱'" class="primary" :disabled="busy || !script.trim()" :title="shortcuts.apply" @click="importScript()">导入谱码</button>
      <button v-else-if="saving && !direct && scoreFile.canWrite" class="primary" :disabled="busy" @click="transfer()"><Save />选择位置…</button>
      <template v-else-if="!direct && !importing">
        <button v-if="kind === 'nota'" class="copy" :disabled="busy" @click="copyScript"><Copy />复制 NotaScript</button>
        <button class="primary" :disabled="busy" @click="transfer()"><Download />下载</button>
      </template>
    </footer>
  </section>
</template>

<style scoped>
.files label { display: flex; gap: 10px; align-items: center }
.files select { flex: 1 }
footer small { margin-right: auto }
.files .drop { height: 64px; border: 1px dashed #7085a2 }
.script { display: grid; gap: 7px }
.script-heading { display: flex; align-items: baseline; justify-content: space-between }
.files textarea {
  width: 100%; height: 124px; min-height: 76px; max-height: 40vh; resize: vertical; padding: 9px;
  background: var(--desk); color: inherit; font: 13px/1.55 ui-monospace, monospace;
  border: 1px solid var(--border); border-radius: 4px;
}
.files textarea:focus { outline: 1px solid var(--accent) }
.files .copy { border-color: var(--border); background: var(--control) }
.warnings { color: #ffce8d }
ul, [role=alert] { max-height: 30vh; overflow: auto; overflow-wrap: anywhere }
ul { padding-left: 20px; margin-bottom: 0 }
[role=alert] { color: #ffac9a; white-space: pre-line }
</style>
