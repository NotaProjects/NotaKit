<script setup lang="ts">
import { computed, nextTick, onMounted, onScopeDispose, ref } from 'vue'
import { pitchName } from '@notakit/vue'
import { Grip, X } from '@lucide/vue'
import { useStudio } from '../../composables/workspace'
import ScorePreview from '../settings/ScorePreview.vue'

const { popup, headerDraft, finishPopup, editor, state, bar, jump, run } = useStudio()
const { anchor, kind, signature, insertAfter, label } = popup.value!
const amount = ref(kind === 'jump' ? (bar.value ?? 0) + 1 : 1)
const panel = ref<HTMLElement>()
const entry = computed(() => state.pendingEntry)
const nextName = computed(() => entry.value?.target.kind === 'rhythm' ? '节奏音' :
  entry.value?.target.pitches.map(pitchName).join(' + ') || '休止符')
const pendingName = computed(() => {
  const p = entry.value?.pitch
  return !p ? '休止符' : p === 'rhythm' ? '节奏音' : pitchName(p)
})
const replaceLabel = computed(() => {
  if (!entry.value?.reason && pendingName.value === nextName.value) return '沿用 ' + nextName.value
  return '用 ' + pendingName.value + ' 替换 ' + nextName.value
})
const heading = computed(() => {
  if (kind === 'entry') return '第 ' + ((entry.value?.bar ?? 0) + 1) + ' 小节 · 下一音 ' + nextName.value
  if (kind === 'jump') return '定位小节'
  if (kind === 'insert') return insertAfter == null ? '在末尾插入空小节' : '在第 ' + (insertAfter + 1) + ' 小节后插入'
  if (kind === 'title') return label
  const data = editor.getSignature(signature)
  const field = signature!.kind as 'key' | 'time' | 'clef'
  const name = { key: '调号', time: '拍号', clef: '谱号' }[field]
  const staff = field === 'clef' ? ' · ' + (signature?.staff || editor.getStaves()[0]?.label || '谱表 1') : ''
  if (data.bar === undefined) return '谱首' + name + staff
  return '从第 ' + (data.bar + 1) + ' 小节起' + { key: '转调', time: '变拍', clef: '换谱号' }[field] + staff
})
const scope = computed(() => {
  if (!signature || (signature.kind !== 'key' && signature.kind !== 'time')) return ''
  const until = editor.getSignature(signature).until(signature.kind)
  if (until === 0) return '首节已有单独设置'
  return until ? '至第 ' + until + ' 小节' : '至曲末'
})
function close() {
  if (entry.value) editor.resolveEntry('cancel')
  popup.value = undefined
  nextTick(editor.focus)
}
function submit() {
  if (kind === 'jump') jump(amount.value - 1)
  if (kind === 'insert') run(() => editor.insertBlankMeasures(amount.value, insertAfter))
  finishPopup()
  nextTick(editor.focus)
}
const area = document.querySelector('.desk .score-canvas')!
let x0 = area.scrollLeft, y0 = area.scrollTop
let moved = false
let grabX = 0, grabY = 0
function place(left: number, top: number) {
  const el = panel.value!
  el.style.left = Math.max(6, Math.min(left, innerWidth - el.offsetWidth - 6)) + 'px'
  el.style.top = Math.max(6, Math.min(top, innerHeight - el.offsetHeight - 6)) + 'px'
}
function grab(e: PointerEvent) {
  if (!e.isPrimary || e.button !== 0) return
  const box = panel.value!.getBoundingClientRect()
  grabX = e.clientX - box.left
  grabY = e.clientY - box.top
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}
function drag(e: PointerEvent) {
  if (!(e.currentTarget as HTMLElement).hasPointerCapture(e.pointerId)) return
  moved = true
  place(e.clientX - grabX, e.clientY - grabY)
}
function nudge(e: KeyboardEvent) {
  const step = e.shiftKey ? 40 : 10
  const dx = e.key === 'ArrowRight' ? step : e.key === 'ArrowLeft' ? -step : 0
  const dy = e.key === 'ArrowDown' ? step : e.key === 'ArrowUp' ? -step : 0
  if (!dx && !dy) return
  e.preventDefault()
  moved = true
  const el = panel.value!
  place(el.offsetLeft + dx, el.offsetTop + dy)
}
function position() {
  const el = panel.value!
  // 拖开后，预览重排或窗口缩放只做边界修正，不再跟随谱面。
  if (moved) return place(el.offsetLeft, el.offsetTop)
  const desk = area.getBoundingClientRect()
  const w = el.offsetWidth, h = el.offsetHeight
  const x = anchor ? anchor.left + anchor.width / 2 : desk.x + desk.width / 2
  // 对照谱首上下两处拍号共享一个面板，优先放在整行上方。
  const y = signature && signature.bar == null && signature.at == null && anchor
    ? Math.min(anchor.top, ...Array.from(area.querySelectorAll('rect.signature[aria-label^=选择]'), el => el.getBoundingClientRect().top).filter(y => y > desk.top))
    : anchor?.top ?? desk.y + 12
  let top = y + (anchor?.height ?? 0) + 10
  let left = x - w / 2
  if (kind === 'title') top = y - 5
  else if (y - h > desk.top + 8 || top + h > innerHeight) top = y - h - 10
  else if (kind === 'signature' && anchor && y > desk.top + 85 && x + w + 32 < innerWidth) {
    left = x + 25
    top = Math.max(desk.top, y - h + 24)
  }
  place(left, top)
}
function scroll() {
  if (moved || !anchor || kind === 'jump' || kind === 'insert') return
  anchor.x += x0 - area.scrollLeft
  anchor.y += y0 - area.scrollTop
  x0 = area.scrollLeft
  y0 = area.scrollTop
  const bounds = area.getBoundingClientRect()
  if (kind !== 'entry' && (anchor.bottom < bounds.top || anchor.top > bounds.bottom || anchor.right < bounds.left || anchor.left > bounds.right)) {
    finishPopup()
  } else position()
}
const resize = new ResizeObserver(position)
onMounted(() => {
  const el = panel.value!
  resize.observe(el)
  position()
  if (entry.value) el.querySelector<HTMLButtonElement>('.conflict button')?.focus({ preventScroll: true })
  else if (!signature) el.querySelector('input')?.select()
  else el.focus({ preventScroll: true })
  window.addEventListener('resize', position)
  area.addEventListener('scroll', scroll)
})
onScopeDispose(() => {
  resize.disconnect()
  window.removeEventListener('resize', position)
  area.removeEventListener('scroll', scroll)
})
</script>

<template>
  <section ref="panel" class="quick-edit" :class="kind" tabindex="-1" :aria-label="heading">
    <h2 v-if="kind !== 'title'">
      <button class="panel-handle" type="button" title="拖动面板，也可按方向键移动"
        @pointerdown.prevent="grab" @pointermove="drag" @keydown="nudge">
        <Grip />{{ heading }}<small v-if="scope">{{ scope }}</small>
      </button>
      <button v-if="!entry && !signature" aria-label="关闭" @click="close"><X /></button>
    </h2>
    <ScorePreview v-if="signature" :signature="signature" />
    <div v-else-if="entry" class="conflict">
      <small v-if="entry.reason">{{ entry.reason }}</small>
      <div class="pair">
        <button @click="run(() => editor.resolveEntry('insert'))">{{ entry.boundary ? '插入新小节' : '在此插入音符' }}</button>
        <button :disabled="!!entry.reason" @click="run(() => editor.resolveEntry('replace'))">{{ replaceLabel }}</button>
        <button @click="close">取消</button>
      </div>
    </div>
    <form v-else @submit.prevent="submit">
      <input v-if="kind === 'title'" :aria-label="label" v-model="headerDraft" :placeholder="label" />
      <label v-else>{{ kind === 'jump' ? '小节号' : '数量' }}
        <input type="number" required min="1" :max="kind === 'jump' ? state.barCount : 256" v-model.number="amount" />
      </label>
      <button>{{ kind === 'jump' ? '前往' : kind === 'title' ? '确定' : '插入' }}</button>
    </form>
  </section>
</template>

<style scoped>
.quick-edit { position:fixed; z-index:8; background:var(--surface); border:1px solid var(--border); border-radius:7px; box-shadow:0 5px 22px #0004;
  width:max-content; max-width:calc(100vw - 12px); max-height:calc(100dvh - 12px); overflow:auto; outline:none }
.signature { width:415px }
.conflict { padding:4px 12px 12px }
.conflict small { display:block; margin-top:6px }
.conflict .pair { margin:4px 0 0; gap:8px }
.conflict .pair button { flex:0 0 auto }
.conflict button:first-child { background:var(--accent); color:var(--desk) }
.signature :deep(.meter-choices) { display:flex; flex-direction:column; gap:5px; padding:0 }
.signature :deep(.meters) { display:flex; gap:3px; height:44px }
.signature :deep(.meters button) { flex:1; height:44px }
.signature :deep(.meter-choices form) { background:transparent; justify-content:end }
.signature :deep(.fraction) { display:flex; width:auto; gap:6px }
.signature :deep(.fraction span) { transform:rotate(-65deg); width:15px; align-self:center }
.signature :deep(.fraction :is(select,input)) { height:30px }
.signature :deep(.meter-choices form button) { height:30px }
.quick-edit h2 { font-size:15px; padding:0 4px; position:sticky; top:0; background:var(--surface); z-index:1 }
.quick-edit .panel-handle {
  flex:1; min-height:34px; height:auto; justify-content:flex-start; padding:5px 6px; gap:5px;
  cursor:grab; user-select:none; touch-action:none; white-space:normal; text-align:left;
}
.quick-edit .panel-handle svg { color:var(--muted) }
.quick-edit .panel-handle:active { cursor:grabbing }
.quick-edit .panel-handle:hover { background:var(--control) }
.quick-edit h2 small { margin-left:auto; font-weight:400; color:var(--muted) }
form, label { display:flex; align-items:center; gap:8px }
form { padding:10px }
input { width:84px }
.title input { width:min(248px,58vw); font-size:17px }
form button { background:var(--accent); color:var(--desk) }
</style>
