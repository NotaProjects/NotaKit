<script setup lang="ts">
import { useViewPages } from './view/viewPages'
import { arrangePages, placePage, translateHits, pageColumns, pageNumbers, type PageArrangement } from './view/pageArrangement'
import ScoreAlert from './view/ScoreAlert.vue'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { playhead } from './view/playhead'
import type { PlaybackPosition } from '../engine/performance'
import type { LayoutResult, LayoutSize } from '../engine/layout'
import { encodeInput, type EncodedInput, type LayoutOptions, type RenderInput } from '../engine/input'
import { loadEngine } from '../engine/host'
import { renderFragment } from '../engine/render'
import { printPages } from '../engine/pages'
import { scoreSvg, standalone } from '../engine/svg'
import { SourceError } from '../notation/reader'
import type { Display } from '../notation/types'
import type { ToolRequest } from './controls/panels'
import { viewBindings, type ViewEditor } from './view/viewHost'

type Input =
  | { source: RenderInput; editor?: ViewEditor | null }
  | { editor: ViewEditor | null; source?: RenderInput }
const props = defineProps<Input & {
  width?: number
  inline?: boolean
  layoutOptions?: LayoutOptions
  mode?: Display
  readonly?: boolean
  zoom?: number
  scrollPastEnds?: boolean
  showBreaks?: boolean
  pageArrangement?: PageArrangement
  showPageNumbers?: boolean
  playback?: PlaybackPosition | null
  followPlayback?: boolean
  onRequestTool?: (request: ToolRequest) => void
  'onUpdate:source'?: (value: RenderInput) => void
}>()
const emit = defineEmits<{
  layout: [size: LayoutSize]
  ready: [ok: boolean]
  'source-error': [error: SourceError]
  'update:source': [value: RenderInput]
}>()
const area = ref<HTMLElement>()
const screen = ref<HTMLElement>()
const paper = ref<HTMLElement>()
const pageRule = ref('')
const positions = computed(() => props.playback !== undefined)
let cursor: ReturnType<typeof playhead> | undefined
function resetCursor() {
  cursor?.dispose()
  cursor = undefined
}
function moveCursor() {
  cursor?.move(props.playback ?? null, !!props.followPlayback)
}
watch([() => props.playback, () => props.followPlayback], moveCursor, { flush: 'post' })
onUnmounted(resetCursor)

// 同一文档中的多份谱面可以有各自的纸型。只取引擎生成的数值，按单页尺寸打印。
function setPrintPage(svg?: SVGSVGElement) {
  if (!svg?.dataset.paper) {
    pageRule.value = ''
    area.value?.style.removeProperty('--nk-print-page')
    return
  }
  const width = parseFloat(svg.getAttribute('width')!)
  const height = parseFloat(svg.getAttribute('height')!)
  const name = 'nota-' + Math.round(width * 1000) + '-' + Math.round(height * 1000)
  area.value?.style.setProperty('--nk-print-page', name)
  pageRule.value = '@page ' + name + ' { size: ' + width + 'pt ' + height + 'pt; margin: 0; }'
}
const mounted = ref(false)
const loaded = ref(false)
const error = ref('')
const binding = computed(() => props.editor ? viewBindings.get(props.editor)?.() : undefined)
// 按字段继承实例设置。宿主重建等值对象时不触发重复排版。
const layoutOptions = computed<LayoutOptions>(previous => {
  const base = props.editor?.layoutOptions
  const local = props.layoutOptions
  const showHeader = local?.showHeader ?? base?.showHeader ?? true
  const pagination = local?.pagination ?? base?.pagination ?? 'source'
  const columnWidthMm = local?.columnWidthMm ?? base?.columnWidthMm
  if (previous && previous.showHeader === showHeader && previous.pagination === pagination &&
      Object.is(previous.columnWidthMm, columnWidthMm)) return previous
  return { showHeader, pagination, columnWidthMm }
})
const editing = computed(() => !!props.editor && !props.readonly)
let committed: SVGSVGElement | undefined
let committedPages: SVGSVGElement[] = []
let arrangedView: { display: SVGSVGElement; root: Element; layout: ReturnType<typeof arrangePages> } | undefined
let retryLayout: (() => void) | undefined

async function start() {
  error.value = ''
  try {
    await loadEngine()
    loaded.value = true
  } catch (e) {
    if (!screen.value || props.editor || props.source === undefined) return
    console.error('制谱资源加载失败', e)
    error.value = '乐谱加载失败'
    emit('ready', false)
  }
}
onMounted(() => { mounted.value = true })

const overflow = ref('')
function clear(message = '', retry?: () => void) {
  resetCursor()
  retryLayout = retry
  overflow.value = ''
  arrangedView = undefined
  committed = undefined
  committedPages = []
  pageNav.update()
  setPrintPage()
  screen.value?.replaceChildren()
  paper.value?.replaceChildren()
  error.value = message
  emit('ready', false)
}

function updatePageNumbers() {
  const sheet = screen.value
  if (!sheet) return
  sheet.querySelector('.nk-page-numbers')?.remove()
  area.value?.style.removeProperty('--nk-number-space')
  if (props.showPageNumbers && sheet.querySelector('svg[data-paper]')) {
    const count = pageNav.count.value
    // 12px 等宽数字按每位 8px 预留，另加纸边与画布边的留白。
    area.value?.style.setProperty('--nk-number-space', (String(count).length * 8 + 13) + 'px')
    sheet.append(pageNumbers(count, props.pageArrangement))
  }
}
watch(() => props.showPageNumbers, updatePageNumbers)

function present(fragment: LayoutResult, output = fragment) {
  const svg = scoreSvg(fragment)
  const page = fragment.updatedPage
  const old = arrangedView
  if (page !== undefined) {
    // 本视图从完整排版开始并独占分页缓存。单页更新带整谱命中表和一个原始纸张组。
    const group = svg.firstElementChild?.firstElementChild
    const original = committed?.firstElementChild?.children[page]
    if (!old || !group || !original || !committedPages[page]) throw Error('谱页已失效，请重新排版')
    original.replaceWith(group)
    committedPages[page].replaceChildren(group.cloneNode(true))
    const { display, root, layout } = old
    const copy = group.cloneNode(true) as SVGGElement
    placePage(copy, layout.translations[page])
    root.children[page].replaceWith(copy)
    translateHits(fragment, layout.pageHeight, layout.translations)
    // 清理旧命中框、选区与拍数提示，保留未改变的谱页。
    while (root.nextSibling) root.nextSibling.remove()
    while (root.previousSibling) root.previousSibling.remove()
    resetCursor()
    finishLayout(display, fragment, output)
    return display
  }
  // 交互层只修改屏幕副本。
  const count = fragment.pages?.length || 1
  const columns = svg.dataset.paper ? pageColumns(props.pageArrangement, count) : 1
  const multiPaper = !!svg.dataset.paper && count > 1
  const display = (editing.value || multiPaper) && output === fragment ? svg.cloneNode(true) as SVGSVGElement : svg
  const sheet = screen.value!
  // 页码测量会触发布局。沿用当前缩放宽度，避免浏览器按 SVG 原始宽度截断滚动位置。
  const previous = sheet.querySelector('svg')
  if (editing.value && previous?.style.width) {
    display.style.width = previous.style.width
    display.style.height = 'auto'
  }
  resetCursor()
  sheet.replaceChildren(display)
  const arranged = multiPaper ? arrangePages(display, fragment, columns) : undefined
  arrangedView = arranged && editing.value && output === fragment
    ? { display, root: display.firstElementChild!, layout: arranged }
    : undefined
  sheet.style.setProperty('--nk-grid-gap', arranged?.gridGap ?? null)
  if (arranged) sheet.append(arranged.sheets)
  retryLayout = undefined
  committed = output === fragment ? svg : scoreSvg(output)
  const starts = arranged?.offsets ?? (fragment.pages?.length ? fragment.pages : [0])
  pageNav.update(starts, columns, arranged?.gap, props.pageArrangement === 'spread')
  committedPages = printPages(committed, output.pages)
  setPrintPage(committedPages[0])
  paper.value!.replaceChildren(...(editing.value || committedPages.length > 1 ? committedPages : []))
  finishLayout(display, fragment, output)
  if (props.showPageNumbers) updatePageNumbers()
  return display
}

function finishLayout(display: SVGSVGElement, fragment: LayoutResult, output: LayoutResult) {
  error.value = ''
  overflow.value = output.size.overflowMessage ?? ''
  emit('layout', output.size)
  emit('ready', !props.editor?.error)
  if (positions.value && fragment.hits) {
    cursor = playhead(screen.value!, display, fragment.hits, pageNav.followPlayhead)
    // 编辑会停止播放。等父组件同步光标后再跟随，避免重排时跳回旧的播放位置。
    nextTick(moveCursor)
  }
}

function focus() {
  if (editing.value && binding.value && !props.editor?.error) area.value?.focus({ preventScroll: true })
}

async function exportSvg() {
  if (props.editor?.error) throw Error(props.editor.error)
  if (!committed) throw Error('请等待谱面完成排版')
  return standalone(committed)
}
/** 取当前排版的单页，页码从 1 起算。与打印共用干净的页面副本。 */
async function exportPageSvg(page: number) {
  if (props.editor?.error) throw Error(props.editor.error)
  if (!committed) throw Error('请等待谱面完成排版')
  if (!Number.isInteger(page) || page < 1 || page > committedPages.length) throw RangeError('页码超出范围')
  return standalone(committedPages[page - 1])
}
const pageNav = useViewPages(area, screen, () => !!props.scrollPastEnds && editing.value)
/** 调整编辑视图比例，让指定的视口坐标尽量停留在原来的谱面位置。 */
async function zoomAt(percent: number, clientX: number, clientY: number) {
  const canvas = area.value
  const sheet = screen.value
  if (!canvas || !sheet || !editing.value || !props.editor || props.zoom !== undefined) return
  const bounds = canvas.getBoundingClientRect()
  const x = clientX >= bounds.left && clientX <= bounds.right ? clientX : bounds.left + bounds.width / 2
  const y = clientY >= bounds.top && clientY <= bounds.bottom ? clientY : bounds.top + bounds.height / 2
  const before = sheet.getBoundingClientRect()
  if (!before.width || !before.height) return
  props.editor.setZoom(percent)
  await nextTick()
  const after = sheet.getBoundingClientRect()
  canvas.scrollLeft += after.left + (x - before.left) * after.width / before.width - x
  canvas.scrollTop += after.top + (y - before.top) * after.height / before.height - y
}
defineExpose({ focus, exportSvg, exportPageSvg, zoomAt, pageCount: pageNav.count, currentPage: pageNav.current,
  pageRange: pageNav.range,
  goToPage: pageNav.goToPage, revealSelection: pageNav.revealSelection })

// v-model 显式绑定会话文档。普通 :source 只在没有编辑器时用于展示。
watch(
  () => props['onUpdate:source'] && props.source !== undefined ? binding.value : undefined,
  (session, _, cleanup) => {
    if (!session) return
    cleanup(session.bindSource({
      read: () => props.source,
      update: value => emit('update:source', value),
      invalid: e => emit('source-error', e),
    }))
  },
  { immediate: true }
)

// 按内容监听。父组件响应 layout 时即使重新构造同一份乐谱，也不会触发下一轮排版。
const content = computed<EncodedInput | Error | null | undefined>(previous => {
  // 有实例时直接使用会话，父组件回写 source 不触发重复解析或重挂交互。
  if (props.editor) return
  if (props.source === undefined) return props.editor === null ? null : Error('请提供 source 或 editor')
  try {
    const input = encodeInput(props.source)
    if (previous && !(previous instanceof Error) && previous.json === input.json && previous.data === input.data)
      return previous
    return input
  } catch (e) {
    return e instanceof Error ? e : Error(String(e))
  }
})

watch([
  mounted, content, binding, editing, () => !props.editor && loaded.value,
  () => !editing.value && binding.value?.revision,
  () => !editing.value && (props.width ?? binding.value?.width ?? 480),
  () => !editing.value && props.mode,
  () => !editing.value && props.pageArrangement,
  () => !editing.value && layoutOptions.value,
  positions,
], ([ready, input, session, editable], _, cleanup) => {
  if (!ready || !area.value || !screen.value || !paper.value) return
  if (input === null) {
    resetCursor()
    // 未提供独立谱源时只保留已提交的 SVG。单页原件从打印容器移回屏幕，多页保留分页副本。
    if (!committed) return clear()
    screen.value.replaceChildren(committed)
    emit('ready', true)
    return
  }
  if (session) loaded.value = true
  if (input && !(input instanceof Error) && !loaded.value) {
    if (committed) clear()
    void start()
    return
  }
  try {
    if (input instanceof Error) throw input
    if (!session && !input) return clear()
    if (session && editable) {
      cleanup(session.attach({
        area: area.value, screen: screen.value, focus, present, clear,
        get layoutOptions() { return layoutOptions.value },
        get mode() { return props.mode },
        get width() { return props.width },
        get zoom() { return props.zoom },
        get showBreaks() { return props.showBreaks },
        get pageArrangement() { return props.pageArrangement },
        get requestTool() { return props.onRequestTool },
      }))
      return
    }
    const width = props.width ?? session?.width ?? 480
    const settings = { width, mode: props.mode, layoutOptions: layoutOptions.value }
    const fragment = input ? renderFragment(input, settings, positions.value) : session?.render(settings, positions.value)
    if (fragment) present(fragment)
    else clear()
  } catch (e) {
    console.error('乐谱显示失败', e)
    clear(e instanceof SourceError ? '请检查谱码' : '乐谱暂时无法显示')
    if (e instanceof SourceError) emit('source-error', e)
  }
}, { flush: 'post' })

watch(() => !!props.editor?.error, invalid => emit('ready', !!committed && !invalid), { flush: 'post' })
</script>

<template>
  <span ref="area" :class="editing ? 'nk-canvas nk-theme' : ['nk-view', { inline }]"
    :inert="editing && !!editor?.error" :tabindex="editing ? 0 : undefined" :role="editing ? 'application' : undefined">
    <component :is="'style'" v-if="pageRule">{{ pageRule }}</component>
    <ScoreAlert v-if="editor?.failed" retryable @retry="editor.retry">乐谱编辑器加载失败</ScoreAlert>
    <ScoreAlert v-else-if="error" :retryable="!!retryLayout || (!editor && !loaded)"
      @retry="retryLayout ? retryLayout() : start()">{{ error }}</ScoreAlert>
    <span v-else-if="editor ? !binding : source !== undefined && !loaded" role="status">正在加载制谱引擎…</span>
    <span v-if="editing && overflow" class="width-warning" role="status">{{ overflow }}，请调整内容或栏宽</span>
    <span ref="screen" class="screen" :class="{ tracking: positions }" :role="editing ? undefined : 'img'" :aria-label="editing ? undefined : '乐谱'"></span>
    <span ref="paper" :class="editing ? 'print' : 'paper'" aria-hidden="true"></span>
  </span>
</template>

<style scoped>
.width-warning { display:none }
.tracking { position: relative }
.screen :deep(.nk-page-numbers) { display: none }
.tracking :deep(.nk-playhead) { display: none }
@media screen {
  .screen:has(> .nk-page-numbers) { position: relative }
  .screen :deep(.nk-page-numbers) {
    position: absolute; inset: 0; display: grid; grid-auto-rows: 1fr; pointer-events: none;
    color: var(--nk-page-number-color, currentColor); font: 500 12px/16px system-ui, sans-serif;
    font-variant-numeric: tabular-nums;
  }
  .screen :deep(.nk-page-numbers > span) { align-self: start; justify-self: start }
  .screen :deep(.nk-page-numbers.horizontal > span) { transform: translate(5px, -19px) }
  .screen :deep(.nk-page-numbers:is(.vertical,.spread) > span) { transform: translate(calc(-100% - 5px), 5px) }
  .screen :deep(.nk-page-numbers.spread > span:nth-child(even)) { justify-self: end; transform: translate(calc(100% + 5px), 5px) }
  .tracking :deep(.nk-playhead) {
    display: block; position: absolute; width: 3px; margin-left: -1.5px; border-radius: 2px;
    background: var(--nk-playhead, #098a78); opacity: .8; pointer-events: none; z-index: 1;
  }
  .width-warning { display:block; position:absolute; top:4px; left:8px; font-size:13px; color:var(--nk-danger); pointer-events:none }
}
.nk-view, .nk-view .screen { display: block }
.nk-view.inline { display: inline-block; max-width: 100%; vertical-align: middle; break-inside: avoid }
.nk-view.inline .screen { line-height: 0 }
.paper {
  display: none;
}
.nk-view :deep(svg) {
  display: block;
}
.nk-view .screen :deep(svg) {
  overflow: visible;
}
@media screen {
  .nk-canvas:has(.screen svg[data-paper]) { background: var(--nk-paper-surround, #858b961f) }
  .nk-canvas:has(.nk-page-numbers:is(.vertical,.spread)) {
    padding-inline: max(var(--nk-canvas-padding, var(--nk-side-padding)), var(--nk-number-space));
  }
  .nk-canvas:has(.nk-page-numbers.horizontal) { padding-top: max(var(--nk-canvas-padding, 40px), 20px) }
  .nk-view:has(.nk-page-numbers:is(.vertical,.spread)) { padding-inline: var(--nk-number-space) }
  .nk-view:has(.nk-page-numbers.horizontal) { padding-top: 20px }
  .screen :deep(svg[data-paper]) {
    color-scheme: light;
    background: white;
    box-shadow: 0 1px 5px #18203530;
  }
  .screen:has(> .nk-sheets) { position: relative; isolation: isolate }
  .nk-view .screen:has(> .nk-sheets) { width: fit-content; max-width: 100% }
  .screen:has(> .nk-sheets) :deep(svg[data-paper]) { background: transparent; box-shadow: none }
  .screen :deep(.nk-sheets) {
    position: absolute; inset: 0; z-index: -1; display: grid; grid-auto-rows: 1fr; pointer-events: none;
  }
  .screen :deep(.nk-sheets > span) { background: white; box-shadow: 0 1px 5px #18203530 }
  .screen :deep(.nk-sheets), .screen :deep(.nk-page-numbers) {
    gap: var(--nk-grid-gap, 0px);
  }
  /* 只替换引擎的黑色墨迹。保持交互高亮优先，打印和独立 SVG 沿用原色。 */
  .screen :deep(:where([fill="black"], [fill="rgb(0,0,0)"])) {
    fill: light-dark(black, white);
  }
  .screen :deep(:where([stroke="black"], [stroke="rgb(0,0,0)"])) {
    stroke: light-dark(black, white);
  }
  .nk-view .screen :deep(svg) {
    max-width: 100%;
    height: auto;
  }
}
@media print {
  .nk-view:has(.screen svg[data-paper]), .nk-canvas:has(.screen svg[data-paper]) {
    page: var(--nk-print-page);
  }
  .nk-view:has(.paper:not(:empty)) .screen {
    display: none;
  }
  .paper:not(:empty) {
    display: block;
  }
  .paper :deep(svg + svg) {
    break-before: page;
  }
}
</style>
