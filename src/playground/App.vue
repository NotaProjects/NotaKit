<script setup lang="ts">
import ThemeColor from './settings/ThemeColor.vue'
import { computed, defineAsyncComponent, nextTick, onUnmounted, ref, shallowRef, useTemplateRef } from 'vue'
import type { PlaybackPosition } from '../engine/performance'
import {
  Ellipsis, FolderOpen, Share2, Printer, FilePlus2, CodeXml, Copy, X, ArrowUpRight,
  PanelTop, TextCursorInput, Keyboard, FilePenLine, PanelsTopLeft,
} from '@lucide/vue'
import NotaEditor from '../editor/NotaEditor.vue'
import NotaView from '../editor/NotaView.vue'
import { compositionExample, vueExample } from './demos/example'
import StartPage from './StartPage.vue'
import InlineDemo from './demos/InlineDemo.vue'
import EditorOptions from './settings/EditorOptions.vue'
import { useNotaPanels, type EditorMode, type KeyboardTool } from '../index'
import HeadlessDemo from './demos/HeadlessDemo.vue'
import CompositionDemo from './demos/CompositionDemo.vue'
import { inlineScores, melody, questions, type Scene } from './scenes'
import SourcePanel from './SourcePanel.vue'
import { parseSource, type Display } from '../notation'
import { openDropWindow } from '../../studio/src/services/dropWindow'
import TransferDialog from './transfer/TransferDialog.vue'
import { downloadFile, usePreferences } from './settings/preferences'
import { blank, defaultSample, sampleGroups, samples, syntaxSamples } from './samples'

const editor = ref<InstanceType<typeof NotaEditor>>()
const PlaybackDemo = defineAsyncComponent(() => import('./demos/PlaybackDemo.vue'))
const audio = ref(false)
const cursor = shallowRef<PlaybackPosition | null>(null)
const ready = ref(false)
const mounted = ref(false)
const showSource = ref(false)
const source = ref<string>(samples[defaultSample])
const view = ref<InstanceType<typeof NotaView>>()
type Page = 'start' | 'editor' | 'view' | Scene['kind']
function isScene(name: string): name is Scene['kind'] {
  return name === 'exam' || name === 'floating' || name === 'headless' || name === 'inline'
}
function currentPage(): Page {
  const name = location.hash.slice(1)
  if (name === 'setup') return 'editor'
  return name === 'editor' || name === 'view' || isScene(name) ? name : 'start'
}
const page = ref<Page>(currentPage())
const start = computed(() => page.value === 'start')
const preview = computed(() => page.value === 'view')
const composing = computed(() => isScene(page.value))
const visitedEditor = ref(start.value || page.value === 'editor')
const phone = matchMedia('(max-width: 650px)').matches
const scenes = ref<Record<Scene['kind'], Scene>>({
  inline: { kind: 'inline', scores: inlineScores, toolbar: false, keyboard: false },
  exam: { kind: 'exam', active: 0, questions, toolbar: !phone, keyboard: phone },
  headless: { kind: 'headless', source: melody, toolbar: false, keyboard: false },
  floating: { kind: 'floating', source: melody, toolbar: true, keyboard: false },
})
const lastScene = ref<Scene['kind']>(isScene(page.value) ? page.value : 'exam')
const scene = computed(() => scenes.value[lastScene.value])
const inactive = computed(() => scene.value.kind === 'exam' && scene.value.active < 0)
const inlineDemo = useTemplateRef('inlineDemo')
const viewReady = ref(false)
const scriptReady = ref(false)
function onViewReady(ok: boolean) {
  viewReady.value = ok
  if (ok) scriptReady.value = true
}
const mode = ref<Display>()
const symbols = ref(false)
const draft = ref(source.value)
const valid = ref(source.value)
const error = ref('')
const examples: Record<string, string> = { ...samples, ...syntaxSamples }

// 只在离开预览时提交有效谱码，避免输入过程反复重建编辑会话。
function switchPage(next: Page) {
  transfer.value = undefined
  more.value = false
  if (page.value === next) return
  audio.value = false
  cursor.value = null
  if (page.value === 'editor' && editor.value) useNotaPanels(editor.value.editor).closeAll()
  if (preview.value) {
    if (previewSample) {
      loadWork(previewSample, valid.value)
    } else source.value = valid.value
    previewSample = ''
    viewReady.value = false
  }
  if (next === 'view' && valid.value !== source.value) {
    mode.value = undefined
    updateDraft(source.value)
  }
  if (isScene(next)) lastScene.value = next
  if (next === 'start') showCode.value = false
  if (next === 'editor' && location.hash === '#setup') showCode.value = true
  if (next === 'editor' || next === 'start') visitedEditor.value = true
  page.value = next
  window.scrollTo(0, 0)
  syncPath()
}
function syncPath() {
  const hash = start.value ? '' : page.value === 'editor' && showCode.value ? '#setup' : '#' + page.value
  if (location.hash !== hash) history.replaceState(null, '', location.pathname + location.search + hash)
}
function toggleCode() {
  showCode.value = !showCode.value
  syncPath()
}
function followHash() {
  if (page.value === 'editor' && currentPage() === 'editor') showCode.value = location.hash === '#setup'
  switchPage(currentPage())
}
window.addEventListener('hashchange', followHash)
onUnmounted(() => window.removeEventListener('hashchange', followHash))

function updateDraft(text: string) {
  draft.value = text
  try {
    const score = parseSource(text)
    symbols.value = score.notation.tail.length > 0
    if (symbols.value) mode.value = undefined
    valid.value = text
    error.value = ''
  } catch (e) {
    if (preview.value) {
      audio.value = false
      cursor.value = null
    }
    error.value = (e as Error).message
  }
}
const canExport = computed(() => preview.value ? viewReady.value && !error.value : ready.value)
const showCode = ref(location.hash === '#setup')
const hideModes = ref(false)
const hideHeader = ref(false)
const continuous = ref(false)
const column = ref<number | ''>('')
const layoutOptions = computed(() => ({
  showHeader: !hideHeader.value,
  pagination: continuous.value ? 'continuous' as const : 'source' as const,
  columnWidthMm: column.value && column.value > 0 && column.value <= 2000 ? column.value : undefined,
}))
const keyboardTools = ref<KeyboardTool[]>([])
const editorMode = ref<EditorMode>('mixed')
const title = computed(() => ({
  start: '', inline: '自由组合 · 题干插谱',
  editor: 'NotaEditor · 可视化制谱', view: 'NotaView · 只读谱面',
  exam: '自由组合 · 乐理试卷', floating: '自由组合 · 浮动工具栏', headless: '自由组合 · 自定义控件',
})[page.value])
const code = computed(() => composing.value
  ? compositionExample(scene.value)
  : preview.value ? vueExample(true, valid.value, mode.value, layoutOptions.value) : vueExample(false, source.value, undefined, layoutOptions.value, {
    panelMode: panelMode.value, theme: theme.value, inputMode: inputMode.value,
    hideModes: hideModes.value, keyboardTools: keyboardTools.value,
  }))
const repo = 'https://github.com/VisoTC/NotaKit'
const docs = repo + '/blob/main/docs/'
const guideKey = 'notakit.playground.guideClosed'
const guide = ref(true)
try {
  guide.value = !localStorage.getItem(guideKey)
} catch { /* 浏览器可能禁用本地存储。 */ }
function dismissGuide() {
  guide.value = false
  try {
    localStorage.setItem(guideKey, '1')
  } catch { /* 仅本次关闭。 */ }
}
async function copy(text: string, label: string) {
  try {
    await navigator.clipboard.writeText(text)
    notify('已复制' + label)
  } catch {
    notify('无法访问剪贴板，请手动复制代码')
  }
}
const { theme, panelMode, panelLayout, inputMode } = usePreferences(
  () => !!editor.value && useNotaPanels(editor.value.editor).hasOpenPanels,
)
const name = ref(defaultSample)
const revision = ref(0)
const hasWork = computed(() => revision.value > 0 || source.value !== samples[defaultSample])
function loadWork(title: string, text: string) {
  const instance = editor.value
  if (instance) {
    instance.load(text)
    // 同一份谱码作为新文件打开时，也要隔离撤销历史。
    if (instance.editor.canUndo || instance.editor.canRedo) instance.replaceScore(instance.getScoreJSON())
  }
  source.value = text
  name.value = title
  revision.value++
}
function restoreDraft(title: string, data: string) {
  editor.value!.restore(data)
  source.value = editor.value!.getSource()
  name.value = title
  revision.value++
}
const windows = new AbortController()
onUnmounted(() => windows.abort())
function continueInStudio() {
  const text = preview.value ? valid.value : source.value
  if (!text.trim()) return notify('请先输入乐谱')
  if (parseSource(text).snapshot.score.body.Symbols) {
    notify('Studio 暂不支持无谱线符号，请在 Playground 中继续编辑')
    return
  }
  const file = new File([text], (previewSample || name.value) + '.nota', { type: 'text/plain' })
  if (!openDropWindow(Promise.resolve({ file, unsaved: true }), notify, windows.signal, '../studio/')) {
    notify('浏览器拦截了新窗口，请允许弹窗后重试，或下载乐谱文件后在 Studio 打开')
  }
}
const transfer = ref<'share' | 'open'>()
const transferDialog = useTemplateRef('transferDialog')
const dragging = ref(false)
function dragOver(event: DragEvent) {
  if (!event.dataTransfer?.types.includes('Files')) return
  event.preventDefault()
  if (transfer.value || document.querySelector('dialog[open]')) return
  dragging.value = mounted.value && (start.value || page.value === 'editor')
  event.dataTransfer.dropEffect = dragging.value ? 'copy' : 'none'
}
function dragLeave(event: DragEvent) {
  if (!event.relatedTarget) dragging.value = false
}
async function drop(event: DragEvent) {
  dragging.value = false
  if (!event.dataTransfer?.types.includes('Files')) return
  event.preventDefault()
  if (!mounted.value || (!start.value && page.value !== 'editor')) return
  if (transfer.value === 'share' || (!transfer.value && document.querySelector('dialog[open]'))) return
  // 拖放事件结束后浏览器会清空 DataTransfer，先取出文件。
  const files = Array.from(event.dataTransfer.files)
  transfer.value = 'open'
  await nextTick()
  transferDialog.value?.read(files)
}
window.addEventListener('dragover', dragOver)
window.addEventListener('dragleave', dragLeave)
window.addEventListener('drop', drop)
onUnmounted(() => {
  window.removeEventListener('dragover', dragOver)
  window.removeEventListener('dragleave', dragLeave)
  window.removeEventListener('drop', drop)
})
const more = ref(false)
let previewSample = ''
const message = ref('')
let timer: ReturnType<typeof setTimeout>
function notify(text: string) {
  message.value = text
  clearTimeout(timer)
  timer = setTimeout(() => (message.value = ''), 2800)
}
onUnmounted(() => clearTimeout(timer))

function onReady(ok: boolean) {
  ready.value = ok
  if (ok) mounted.value = true
}

function sample(event: Event) {
  const select = event.target as HTMLSelectElement
  const text = examples[select.value]
  if (preview.value) {
    mode.value = undefined
    updateDraft(text)
    previewSample = select.value
  } else {
    loadWork(select.value, text)
  }
  select.value = ''
}
async function download() {
  try {
    const svg = await (preview.value ? view.value! : editor.value!).exportSvg()
    downloadFile((preview.value ? '乐谱' : name.value) + '.svg', svg, 'image/svg+xml')
  } catch (e) {
    notify('导出失败。' + String(e))
  }
}
function print() {
  more.value = false
  nextTick(() => window.print())
}
</script>

<template>
  <div class="nk-playground nk-theme" :class="{ composing }" :style="{ '--nk-brand': composing ? undefined : theme }">
    <header>
      <nav class="brand" aria-label="组件与文档">
        <h1 class="site-logo">
          <a href="../" aria-label="NotaKit 首页">NotaKit</a> <small>Playground</small>
        </h1>
        <div class="component-tabs" role="group" aria-label="体验组件">
          <button :aria-pressed="start" @click="switchPage('start')">开始</button>
          <button :aria-pressed="page === 'editor'" @click="switchPage('editor')">NotaEditor</button>
          <button :aria-pressed="composing" @click="switchPage(lastScene)">自由组合</button>
          <button :aria-pressed="preview" @click="switchPage('view')">NotaView</button>
        </div>
        <div class="resources">
          <button v-if="!start" :aria-expanded="showCode" @click="toggleCode"><CodeXml />接入代码</button>
          <button v-if="!start && !composing" :disabled="!canExport" @click="continueInStudio" aria-label="在 Studio 中继续编辑"><span class="studio-label">在 Studio 中继续编辑</span><span class="studio-short">去 Studio</span><ArrowUpRight /></button>
          <a v-else href="../studio/" :target="start && !hasWork ? '_self' : '_blank'" rel="noopener">Studio<ArrowUpRight /></a>
          <a :href="docs + 'vue.md'" target="_blank" rel="noopener">文档<ArrowUpRight /></a>
          <a :href="repo" target="_blank" rel="noopener">GitHub<ArrowUpRight /></a>
        </div>
      </nav>
      <nav v-if="composing" class="score-actions scene-actions" :class="{ 'inline-actions': page === 'inline' }" aria-label="组合布局">
        <div class="scene-list" role="group" aria-label="使用场景">
          <button :aria-pressed="page === 'exam'" @click="switchPage('exam')"><FilePenLine />乐理试卷</button>
          <button :aria-pressed="page === 'inline'" @click="switchPage('inline')"><TextCursorInput />题干插谱</button>
          <button :aria-pressed="page === 'floating'" @click="switchPage('floating')"><PanelsTopLeft />浮动工具栏</button>
          <button :aria-pressed="page === 'headless'" @click="switchPage('headless')"><CodeXml />自定义控件</button>
        </div>
        <div class="spacer"></div>
        <div v-if="page !== 'inline'" class="pieces" role="group" aria-label="显示组件">
          <button :aria-pressed="!inactive && scene.toolbar" :disabled="inactive"
            @click="scene.toolbar = !scene.toolbar"><PanelTop />工具栏</button>
          <button :aria-pressed="!inactive && scene.keyboard" :disabled="inactive"
            @click="scene.keyboard = !scene.keyboard"><Keyboard />软键盘</button>
        </div>
        <button :disabled="page === 'inline' && !inlineDemo?.printable" @click="print"><Printer />打印</button>
      </nav>
      <nav v-else-if="!start" class="score-actions" :class="{ preview }" aria-label="乐谱操作">
        <button v-if="!preview" :disabled="!mounted" @click="transfer = 'open'"><FolderOpen />打开乐谱</button>
        <select :disabled="preview ? !scriptReady : !mounted" aria-label="加载示例" @change="sample">
          <option value="" disabled selected>示例谱</option>
          <optgroup v-for="(group, label) in sampleGroups" :key="label" :label="label">
            <option v-for="(_, name) in group" :key="name">{{ name }}</option>
          </optgroup>
          <optgroup v-if="preview" label="语法示例">
            <option v-for="(_, name) in syntaxSamples" :key="name">{{ name }}</option>
          </optgroup>
        </select>
        <select v-if="preview" v-model="mode" class="view-mode" aria-label="预览谱式" :disabled="symbols">
          <option :value="undefined">{{ symbols ? '无谱线' : '跟随谱码' }}</option>
          <option value="staff">五线谱</option>
          <option value="jianpu">简谱</option>
          <option value="mixed">简五对照</option>
          <option value="single">单线谱</option>
        </select>
        <div class="spacer"></div>
        <button :aria-expanded="audio" :disabled="!audio && !canExport" @click="audio = !audio">播放与试听</button>
        <button v-if="preview" :disabled="!canExport" @click="print"><Printer />打印</button>
        <div v-else class="extra" @keydown.esc="more = false" @focusout="!($event.currentTarget as HTMLElement).contains($event.relatedTarget as Node) && (more = false)">
          <button class="more" :aria-expanded="more" @click="more = !more"><Ellipsis />更多</button>
          <div class="extra-items" :class="{ expanded: more }">
            <button :disabled="!mounted" @click="more = false; loadWork('未命名乐谱', blank)"><FilePlus2 />新建</button>
            <button :disabled="!mounted" :aria-expanded="showSource" @click="more = false; showSource = !showSource">谱码</button>
            <select v-if="!showCode" v-model="panelMode" aria-label="面板显示方式" class="panel-mode">
              <option value="auto">自动面板</option>
              <option value="inline">嵌入面板</option>
              <option value="floating">浮动面板</option>
            </select>
            <ThemeColor v-if="!showCode" v-model="theme" />
            <button :disabled="!canExport" @click="print"><Printer />打印</button>
          </div>
        </div>
        <button class="primary" :disabled="!canExport" aria-haspopup="dialog" @click="transfer = 'share'"><Share2 />分享与导出</button>
      </nav>
    </header>
    <div v-if="dragging" class="drop-overlay">松开以打开乐谱</div>
    <TransferDialog ref="transferDialog" v-if="transfer" :action="transfer" :hide-header="hideHeader" :source="preview ? valid : source"
      :name="preview ? previewSample || name : name" :import-script="loadWork" :restore-draft="restoreDraft"
      @close="transfer = undefined" @opened="switchPage('editor')" @svg="download" @copied="notify('已复制 NotaScript')" />
    <main>
      <StartPage v-if="start" :ready="mounted" @open="transfer = 'open'" :source="source"
        :resume="hasWork" />
      <aside v-else-if="showCode" class="example">
        <div>
          <strong>{{ title }}</strong>
          <button aria-label="复制代码" @click="copy(code, 'Vue 示例')"><Copy /><span>复制代码</span></button>
          <button aria-label="关闭接入代码" @click="toggleCode"><X /></button>
        </div>
        <p>在 Vue 3 项目中<a :href="docs + 'vue.md#本地安装'" target="_blank" rel="noopener">安装组件包</a>，将下面的代码粘贴到 App.vue。{{ preview && error ? '示例保留上一次有效谱码。' : '示例包含当前乐谱。' }}</p>
        <section class="config">
          <div v-if="!composing" class="settings">
          <EditorOptions v-if="page === 'editor'" v-model:theme="theme" v-model:panel-mode="panelMode"
            v-model:input-mode="inputMode" v-model:hide-header="hideHeader" v-model:hide-modes="hideModes" v-model:tools="keyboardTools"
            :mode="editorMode" @mode="editor?.setMode($event)" />
          <label v-else-if="preview"><input v-model="hideHeader" type="checkbox" />临时隐藏谱头</label>
          <div class="layout-override">
            <label><input type="checkbox" v-model="continuous" />强制连续排版</label>
            <label>栏宽 <input type="number" v-model.number="column" min="0.01" max="2000" step="any" placeholder="随谱" /> mm</label>
            <small v-if="column !== '' && !layoutOptions.columnWidthMm">栏宽应大于 0 且不超过 2000 mm</small>
          </div>
          </div>
          <pre tabindex="0"><code>{{ code }}</code></pre>
        </section>
      </aside>
      <aside v-else-if="guide && !preview" class="guide">
        <template v-if="composing">
          <strong v-if="page !== 'inline'">共享一个编辑器</strong>
          <span v-if="page === 'inline'">点题干或选项里的谱例修改，确定后只替换这一处。</span>
          <span v-else-if="page === 'exam'">点击题目切换编辑，点「完成」保留修改。</span>
          <span v-else-if="page === 'headless'">选一个音，用下方的自定义按键修改。打开右上方的工具栏或软键盘，试试接着编辑和撤销。</span>
          <span v-else>拖动工具栏改变位置，展开软键盘后可用它输入。</span>
        </template>
        <template v-else>
          <span>点选音符开始编辑，按 <kbd>N</kbd> 连续录入。在「谱面设置 → 谱头」填写标题和署名。</span>
          <a :href="docs + 'music-syntax.md'" target="_blank" rel="noopener">谱码语法 ↗</a>
        </template>
        <button aria-label="关闭引导" @click="dismissGuide"><X /></button>
      </aside>
      <PlaybackDemo v-if="audio" :editor="preview ? undefined : editor?.editor" :source="preview ? valid : undefined"
        @cursor="cursor = $event" />
      <InlineDemo ref="inlineDemo" v-if="page === 'inline' && scene.kind === 'inline'" v-model:scores="scene.scores" />
      <HeadlessDemo v-else-if="composing && scene.kind === 'headless'" v-model:source="scene.source"
        :toolbar="scene.toolbar" :keyboard="scene.keyboard" />
      <CompositionDemo v-else-if="composing && (scene.kind === 'exam' || scene.kind === 'floating')" :key="scene.kind" :scene="scene" v-model:panel-layout="panelLayout" />
      <SourcePanel :key="revision" v-show="showSource && page === 'editor'" :source="source" @apply="source = $event" @close="showSource = false" />
      <section v-if="preview" class="live-preview" aria-label="谱码实时预览">
        <div class="viewer">
          <NotaView ref="view" :layout-options="layoutOptions" :source="valid" :mode="mode"
            :playback="audio ? cursor : undefined" follow-playback @ready="onViewReady" />
        </div>
        <div class="script-panel">
          <div>
            <label for="live-source">NotaScript</label>
            <a :href="docs + 'music-syntax.md'" target="_blank" rel="noopener">语法指南 ↗</a>
            <button @click="copy(draft, '谱码')"><Copy />复制谱码</button>
          </div>
          <textarea id="live-source" :value="draft" :disabled="!scriptReady" rows="4" spellcheck="false" autocapitalize="off"
            :aria-invalid="!!error" aria-describedby="parse-result"
            @input="updateDraft(($event.target as HTMLTextAreaElement).value)" />
          <p id="parse-result" aria-live="polite">
            <span v-if="error" role="alert">{{ error }}。上方保留上一次有效谱面。</span>
            <span v-else-if="viewReady">解析成功</span>
          </p>
        </div>
      </section>
      <div v-if="visitedEditor" v-show="page === 'editor'">
        <NotaEditor
          ref="editor"
          :playback="audio && page === 'editor' ? cursor : undefined"
          follow-playback
          v-model:source="source"
          v-model:input-mode="inputMode"
          :panel-mode="panelMode"
          :keyboard-tools="keyboardTools"
          :layout-options="layoutOptions"
          :hide-modes="hideModes"
          @update:mode="editorMode = $event"
          v-model:panel-layout="panelLayout"
          :theme="theme"
          @ready="onReady"
        />
      </div>
      <div v-if="message" role="status">{{ message }}</div>
    </main>
  </div>
</template>
