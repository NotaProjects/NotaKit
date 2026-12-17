<script lang="ts">
// 手动 popover 按打开顺序叠放，普通 z-index 无法改变顶层顺序。
let front: HTMLElement | undefined
</script>
<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { Copy, Grip, X } from '@lucide/vue'
import type { PanelLayout, ToolPage } from '../../api'
import { panelHandle, useFloatingPanel } from './floating'
import ToolControl from '../ToolControl.vue'
import PanelPin from './PanelPin.vue'

const props = defineProps<{
  target: HTMLDialogElement | 'body'
  category?: string
  activation?: number
  floating: boolean; kind: ToolPage['kind']; theme?: string; keyboard: boolean; pinnable: boolean
  anchor: () => { x: number; top: number; bottom: number } | undefined
}>()
const layout = defineModel<PanelLayout>('layout', { required: true })
const pinned = defineModel<boolean>('pinned', { required: true })
const emit = defineEmits<{ close: []; escape: [event: KeyboardEvent]; duplicate: [layout: PanelLayout] }>()
const labels: Record<ToolPage['kind'], string> = {
  marks: '符号', tuplet: '连音组', finger: '指法', annotation: '标注', metronome: '节拍器速度', barline: '小节线',
  display: '谱面设置', time: '拍号', key: '调号', clef: '谱号', lyrics: '歌词', help: '操作帮助',
}
const title = computed(() => props.category || labels[props.kind])
// 需要继续在谱面上选音的操作使用非模态浮层。
const modal = computed(() => ['display', 'time', 'key', 'clef', 'lyrics', 'help'].includes(props.kind))
const draggable = computed(() => !props.keyboard && !modal.value)
const host = ref<HTMLElement>()
const { floating: position, handle, place } = useFloatingPanel(host, undefined, (x, y) => {
  layout.value = { ...layout.value, position: { x, y } }
})
const resizable = computed(() => draggable.value && props.kind === 'marks')
function raise() {
  const element = host.value
  if (!element || modal.value || front === element) return
  element.hidePopover?.()
  element.showPopover?.()
  front = element
}
watch(() => props.category, () => { if (props.floating) raise() }, { flush: 'post' })
watch(() => props.activation, () => {
  raise()
  host.value?.querySelector<HTMLElement>('[tabindex]')?.focus({ preventScroll: true })
}, { flush: 'post' })
function duplicate() {
  const box = host.value!.getBoundingClientRect()
  const panels = [...document.querySelectorAll('.nk-floating-panel[data-kind="marks"]')].map(el => el.getBoundingClientRect())
  const viewport = window.visualViewport
  const left = viewport?.offsetLeft ?? 0
  const top = viewport?.offsetTop ?? 0
  const right = left + (viewport?.width ?? document.documentElement.clientWidth) - box.width
  const bottom = top + (viewport?.height ?? document.documentElement.clientHeight) - box.height
  // 从原窗附近向外试放，靠边时反向错开，避免跳到视口另一端。
  let position = { x: box.left, y: box.top }
  search: for (let step = 1; step <= panels.length; step++) {
    for (const dy of [44, -44, 0]) {
      const y = box.top + dy * step
      if (y < top || y > bottom) continue
      for (const dx of dy < 0 ? [-36, 36, 0] : [36, -36, 0]) {
        const x = box.left + dx * step
        if (x < left || x > right) continue
        if (panels.some(p => Math.abs(p.top - y) < 40 && Math.abs(p.left - x) < 32)) continue
        position = { x, y }
        break search
      }
    }
  }
  pinned.value = true
  emit('duplicate', { position, marksSize: layout.value.marksSize })
}
const size = computed(() => {
  const saved = layout.value.marksSize
  if (resizable.value && saved) return { width: saved.width + 'px', height: saved.height + 'px' }
})
function resetSize() {
  layout.value = { position: layout.value.position }
}
const resizeHandle = panelHandle(host, (box, dx, dy) => {
  const viewport = window.visualViewport
  const right = viewport ? viewport.offsetLeft + viewport.width : document.documentElement.clientWidth
  const bottom = viewport ? viewport.offsetTop + viewport.height : document.documentElement.clientHeight
  const marksSize = {
    width: Math.min(right - box.left, Math.max(320, box.width + dx)),
    height: Math.min(bottom - box.top, Math.max(210, box.height + dy)),
  }
  layout.value = { marksSize, position: { x: box.left, y: box.top } }
})
watch(host, (element, _, cleanup) => {
  if (element instanceof HTMLDialogElement) {
    element.showModal()
    cleanup(() => element.close())
  } else if (element) {
    element.showPopover?.()
    front = element
    cleanup(() => {
      if (front === element) front = undefined
      element.hidePopover?.()
    })
    const saved = draggable.value && layout.value.position
    const anchor = props.anchor()
    if (saved) place(saved.x, saved.y)
    else if (anchor) {
      const { width, height } = element.getBoundingClientRect()
      const above = anchor.top - height - 8
      const below = anchor.bottom + 8
      // 工具栏一般紧贴谱面。上边缘只差一行工具栏时，贴顶比遮住第一行音符更便于连续选音。
      const fitsAbove = above >= 8 || (!props.keyboard && height <= anchor.bottom + 24)
      const preferTop = fitsAbove || (below + height > innerHeight && anchor.top > innerHeight - anchor.bottom)
      const left = Math.min(innerWidth - width - 8, anchor.x - width / 2)
      place(Math.max(8, left), preferTop ? Math.max(8, above) : below)
    }
    nextTick(() => element.querySelector<HTMLElement>('[tabindex]')?.focus({ preventScroll: true }))
  }
}, { flush: 'post' })
</script>

<template>
  <slot v-if="!floating" />
  <Teleport v-else :to="target">
    <component :is="modal ? 'dialog' : 'div'" ref="host" class="nk-editor nk-theme nk-floating-panel"
      :style="[{ '--nk-brand': theme }, modal ? undefined : [position, size]]" :class="{ 'nk-sized': size }" :data-kind="kind"
      :popover="modal ? undefined : 'manual'" :aria-label="title" :data-category="category"
      @pointerdown.capture="raise" @cancel.prevent="$emit('close')" @keydown.esc.capture="$emit('escape', $event)">
      <div class="nk-panel-title">
        <button v-if="draggable" class="nk-panel-drag" type="button" aria-label="拖动面板"
          title="拖动面板，也可按方向键移动" v-on="handle"><Grip />{{ title }}</button>
        <strong v-else>{{ title }}</strong>
        <ToolControl v-if="resizable && pinnable" label="复制窗口" hint="复制窗口并固定两个面板" @click="duplicate"><Copy /></ToolControl>
        <PanelPin v-if="pinnable" v-model="pinned" />
        <ToolControl label="返回录入" hint="关闭面板" shortcut="Esc" @click="$emit('close')"><X /></ToolControl>
      </div>
      <slot />
      <button v-if="resizable" type="button" class="nk-resize" aria-label="调整面板大小"
        title="拖动或按方向键调整大小，双击恢复默认" v-on="resizeHandle"
        @dblclick="resetSize" @keydown.home.prevent="resetSize" />
    </component>
  </Teleport>
</template>

<style>
.nk-floating-panel {
  position:fixed; width:min(820px, calc(100vw - 24px)); max-width:none; max-height:calc(100dvh - 24px);
  padding:0; overflow:auto; margin:auto; border:1px solid var(--nk-line); border-radius:14px;
  background:var(--nk-raised); box-shadow:0 12px 42px #19294530, 0 2px 8px #19294510;
}
.nk-floating-panel[popover] { inset:12px auto auto 12px; margin:0; z-index:100 }
.nk-floating-panel::backdrop { background:#17274042 }
.nk-floating-panel[popover]::backdrop { background:transparent }
.nk-panel-title {
  display:flex; align-items:center; gap:4px; padding:2px 8px; position:sticky; top:0; z-index:1;
  color:var(--nk-muted); border-bottom:1px solid var(--nk-line); background:var(--nk-raised);
}
.nk-panel-title strong { flex:1; padding-left:8px }
.nk-panel-title .nk-panel-drag {
  flex:1; justify-content:flex-start; cursor:grab; touch-action:none; user-select:none; font-weight:600;
}
.nk-panel-title .nk-panel-drag:active { cursor:grabbing }
.nk-floating-panel .nk-switch-inner { max-width:none }
.nk-floating-panel[data-kind=help] { width:min(960px, calc(100vw - 24px)) }
.nk-floating-panel[data-category] { width:min(620px, calc(100vw - 24px)) }
.nk-floating-panel:is([data-kind=help], [data-kind=marks]) .nk-switch.with-tabs { height:auto }
.nk-floating-panel .nk-help .nk-switch-head { margin-left:0 }
.nk-floating-panel .nk-panel { height:auto; max-height:min(430px, calc(100dvh - 92px)) }
.nk-floating-panel .nk-panel .nk-mark-scroll { flex:auto }
@container (min-width:760px) {
  .nk-floating-panel .nk-mark-grid { grid-template-columns:repeat(auto-fill, minmax(72px, 1fr)) }
}
.nk-floating-panel[data-kind=help] .nk-help { height:auto; max-height:calc(100dvh - 90px) }
.nk-floating-panel.nk-sized:popover-open { display:flex; flex-direction:column; overflow:hidden }
.nk-sized .nk-panel-title { flex:none }
.nk-sized .nk-switch { flex:1; min-height:0 }
.nk-floating-panel.nk-sized .nk-panel { height:100%; max-height:none }
.nk-floating-panel .nk-resize {
  position:absolute; bottom:0; right:0; width:20px; height:20px; padding:0;
  cursor:nwse-resize; touch-action:none; color:var(--nk-muted);
}
.nk-resize::after {
  content:""; width:12px; height:12px;
  background:linear-gradient(135deg, transparent 45%, currentColor 45% 54%, transparent 54% 68%, currentColor 68% 77%, transparent 77%);
}
@media print { .nk-floating-panel { display:none !important } }
</style>
