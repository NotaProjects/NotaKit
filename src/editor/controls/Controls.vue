<script setup lang="ts">
import { computed, nextTick, onMounted, onScopeDispose, provide, ref, watch } from 'vue'
import {
  useNotaPanels,
  pitchName,
  type PanelMode,
  type PanelLayout,
  type ToolPage,
  type ToolbarPage,
  type NotaEditorInstance,
  type ToolRequest,
} from '../api'
import { labels } from '../marks/catalog'
import { hostGroup } from './host/hosts'
import ToolPanel from './panels/ToolPanel.vue'
import PanelHost from './host/PanelHost.vue'
import NotationTools from './toolbar/NotationTools.vue'
import { ownsView } from './useToolHint'
import { prepareHints } from './hints'
import '../styles/editor.css'

const props = defineProps<{
  editor: NotaEditorInstance; expanded: boolean; panelsOnly?: boolean; hideModes?: boolean; switchable?: boolean
  persistentCategories?: boolean
  theme?: string; panelMode?: PanelMode; onRequestTool?: (request: ToolRequest) => void
}>()
defineEmits<{ switch: [] }>()
const { editor } = props
const { state } = editor
const { page, close, escape, open, generation, trackCopies } = useNotaPanels(editor)
provide(ownsView, () => editor.focused)
const group = hostGroup(editor)
const { toolbars, keyboards } = group
const id = Symbol()
const hosts = props.expanded ? keyboards : toolbars
hosts.push(id)
onScopeDispose(() => {
  hosts.splice(hosts.indexOf(id), 1)
  if (group.owner.value === id) group.owner.value = undefined
  if (!toolbars.length && !keyboards.length) page.value = undefined
})
const primary = computed(() => !props.expanded || !toolbars.length)
const hosting = computed(() => !!page.value && id === (group.owner.value ?? toolbars[0] ?? keyboards[0]))
watch(page, current => {
  if (!current && group.owner.value === id) group.owner.value = undefined
}, { flush: 'sync' })
const floating = computed(() => props.panelMode === 'floating' ||
  (props.panelMode !== 'inline' && !props.expanded))
onMounted(prepareHints)
const position = computed(() => {
  if (state.symbols) return ''
  const { count, first, last, contiguous } = state.selection
  if (!contiguous) return '已选 ' + count + ' 个不连续音符'
  if (count > 1) return `已选 ${count} 个音符，第 ${first + 1} 至 ${last + 1} 音`
  const t = state.position
  if (!t) return ''
  const n = state.note
  if (!n) return '第 ' + (t.bar + 1) + ' 小节'
  const title = n.pitches.map(pitchName).join(' + ') || labels[n.kind ?? ''] || '休止符'
  const voice = state.lanes.length > 1 && t.lane ? t.lane.split('/').filter(Boolean).join(' · ') + ' · ' : ''
  return voice + '第 ' + (t.bar + 1) + ' 小节 · 第 ' + (t.index! + 1) + ' 音 · ' + title
})
const pinned = ref(false)
function canPin(tool: ToolPage) {
  return ['marks', 'tuplet', 'metronome'].includes(tool.kind) && tool.mark === undefined
}
const pinnable = computed(() => !props.persistentCategories && !!page.value && canPin(page.value))
type PanelCopy = { id: number; page: ToolPage; layout: PanelLayout; pinned: boolean; categoryKey?: string; activation?: number }
const copies = ref<PanelCopy[]>([])
watch(() => copies.value.length > 0, (visible, _, cleanup) => {
  if (visible) cleanup(trackCopies(() => { copies.value = [] }))
})
let serial = 0
// 独立分类与用户复制的浮窗共享拖动和关闭逻辑。重新访问分类时保留表单和位置。
watch(generation, () => {
  const request = page.value
  if (!props.persistentCategories || !floating.value || !hosting.value || request?.kind !== 'marks') return
  const categoryKey = request.singleCategory && request.category || '*'
  page.value = undefined
  const existing = copies.value.find(item => item.categoryKey === categoryKey)
  if (existing) {
    if (request.markName) existing.page = request
    existing.activation = generation.value
    return
  }
  const layout = { ...editor.panelLayout }
  const position = layout.position ?? { x: 12, y: 12 }
  let offset = 0
  while (copies.value.some(item => Math.abs((item.layout.position?.y ?? 0) - position.y - offset) < 40)) offset += 44
  layout.position = { x: position.x + offset / 2, y: position.y + offset }
  copies.value.push({ id: ++serial, page: request, layout, pinned: true, categoryKey, activation: generation.value })
})
function switchCopy(copy: PanelCopy, next: ToolPage) {
  if (copy.categoryKey && next.kind !== 'marks') open(next)
  else copy.page = next
}
// 各窗口在打开期间独立布局，编辑器只保存最后一次手动调整。
const primaryLayout = ref<PanelLayout>()
watch(hosting, active => { primaryLayout.value = active && copies.value.length ? editor.panelLayout : undefined })
watch([floating, () => editor.mode, () => editor.error], () => { copies.value = [] })
function arrange(layout: PanelLayout, copy?: PanelCopy) {
  if (copy) copy.layout = layout
  else if (primaryLayout.value) primaryLayout.value = layout
  editor.panelLayout = layout
}
function duplicate(source: ToolPage, layout: PanelLayout) {
  if (hosting.value) primaryLayout.value ??= editor.panelLayout
  copies.value.push({ id: ++serial, page: { kind: 'marks', category: source.category, singleCategory: source.singleCategory }, layout, pinned: true })
}
function dismiss(copy: PanelCopy, event?: KeyboardEvent) {
  if (event?.isComposing || event?.defaultPrevented) return
  event?.stopPropagation()
  event?.preventDefault()
  copies.value = copies.value.filter(item => item.id !== copy.id)
  if (!copies.value.length && !hosting.value) primaryLayout.value = undefined
  nextTick(editor.focus)
}
function finishCopy(copy: PanelCopy) {
  if (copy.pinned && canPin(copy.page) && !(copy.page.kind === 'tuplet' && state.entering)) nextTick(editor.focus)
  else dismiss(copy)
}
watch([hosting, pinnable], () => {
  if (!hosting.value || !pinnable.value) pinned.value = false
})
function finish() {
  if (pinned.value && pinnable.value && !(page.value?.kind === 'tuplet' && state.entering)) nextTick(editor.focus)
  else close()
}
const requested = ref(false)
const root = ref<HTMLElement>()
// 原生模态框外的元素不可交互，即使 popover 已经显示在顶层。
function panelTarget() {
  return root.value?.closest('dialog') ?? 'body'
}
let trigger: HTMLElement | undefined
function capture(event: MouseEvent) {
  requested.value = false
  trigger = (event.target as Element).closest('button') ?? undefined
}
function anchor() {
  const bar = root.value?.querySelector<HTMLElement>('.nk-tools, .nk-keyboard')
  if (!bar) return
  const box = bar.getBoundingClientRect()
  const key = trigger && bar.contains(trigger) ? trigger.getBoundingClientRect() : box
  return { x: key.left + key.width / 2, top: box.top, bottom: box.bottom }
}
function request(kind: ToolbarPage) {
  requested.value = true
  if (props.onRequestTool) {
    page.value = undefined
    props.onRequestTool({ kind })
  } else {
    // 已有面板时原位切换分类。初次打开时遵循点击来源的布局和 panelMode。
    if (!page.value) group.owner.value = id
    open({ kind })
  }
}
function action(event: Event) {
  if (requested.value || page.value || (event.target as Element).closest('.nk-panel')) return
  if ((event.target as Element).closest(event.type === 'change' ? 'select' : 'button')) nextTick(editor.focus)
}
</script>

<template>
  <div ref="root" class="nk-controls nk-editor nk-theme" :style="{ '--nk-brand': theme }"
    @keydown.esc.capture="escape" @click.capture="capture" @click="action" @change="action">
    <template v-if="primary && !panelsOnly">
      <p v-if="editor.error" role="alert">{{ editor.error }}</p>
      <p v-else-if="state.notice" role="status">{{ state.notice }}</p>
      <p v-if="state.sourceError" role="status">此谱请保存为结构化草稿。{{ state.sourceError }}</p>
      <output v-if="!state.symbols" class="nk-sr-only" aria-label="选中音符">{{ position }}</output>
    </template>
    <div class="nk-controls-body" :inert="!!editor.error">
      <NotationTools v-if="!panelsOnly" v-show="!hosting || floating" :primary="primary" :switchable="switchable"
        @page="request" :editor="editor" :numeric="state.numeric" :expanded="expanded" @keyboard="$emit('switch')" />
      <PanelHost v-if="hosting && page" :target="panelTarget()" :floating="floating" :kind="page.kind" :theme="theme"
        :category="page.singleCategory ? page.category : undefined"
        :layout="primaryLayout ?? editor.panelLayout" @update:layout="arrange($event)" @duplicate="duplicate(page, $event)"
        :anchor="anchor" :keyboard="expanded" :pinnable="pinnable" v-model:pinned="pinned"
        @close="close" @escape="escape">
        <ToolPanel :key="generation + '-' + page.kind" :page="page" :numeric="state.numeric" :editor="editor"
          :expanded="expanded && !floating" :hide-modes="hideModes" :floating="floating"
          :pinnable="pinnable && !floating" v-model:pinned="pinned" @switch="page = $event" @close="finish" @back="close" />
      </PanelHost>
      <PanelHost v-for="copy in copies" :key="copy.id" :target="panelTarget()" floating :kind="copy.page.kind"
        :category="copy.page.singleCategory ? copy.page.category : undefined"
        :theme="theme" :layout="copy.layout" @update:layout="arrange($event, copy)" :anchor="anchor" :keyboard="false"
        :pinnable="!copy.categoryKey && canPin(copy.page)" :activation="copy.activation"
        v-model:pinned="copy.pinned" @duplicate="duplicate(copy.page, $event)"
        @close="dismiss(copy)" @escape="dismiss(copy, $event)">
        <slot v-if="copy.categoryKey && $slots.palette" name="palette" :category="copy.page.category" />
        <ToolPanel v-else :key="copy.page.kind + (copy.page.markName || '')" :page="copy.page" :numeric="state.numeric" :editor="editor"
          :expanded="false" :hide-modes="hideModes" floating @switch="switchCopy(copy, $event)"
          @close="finishCopy(copy)" @back="dismiss(copy)" />
      </PanelHost>
    </div>
  </div>
</template>
