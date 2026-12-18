<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { isLength, type NotaEditorInstance } from '../../api'

const props = defineProps<{ editor: NotaEditorInstance }>()
const names = { clef: '谱号', key: '调号', time: '拍号', barlines: '小节线' }
const dimensions = { width: '宽度', line_gap: '线距' }
type Field = keyof typeof dimensions
const print = computed(() => props.editor.state.print)
const interval = computed(() => {
  const n = print.value.bar_numbers
  return typeof n === 'object' ? n.every : undefined
})
function setNumbers(event: Event) {
  const mode = (event.target as HTMLSelectElement).value
  props.editor.setPrint({ bar_numbers: mode === 'off' || mode === 'system' ? mode : { every: mode === 'all' ? 1 : 4 } })
}
function setIntervalCount(event: Event) {
  const el = event.target as HTMLInputElement
  if (el.validity.valid && el.valueAsNumber !== interval.value) props.editor.setPrint({ bar_numbers: { every: el.valueAsNumber } })
  else el.value = String(interval.value)
}
const count = ref(4)
watch(() => print.value.lines, lines => {
  if (typeof lines === 'object') count.value = lines.fixed
}, { immediate: true })
function setLines(event: Event) {
  const value = (event.target as HTMLSelectElement).value
  props.editor.setPrint({ lines: value === 'fixed' ? { fixed: count.value } : value === 'phrase' ? 'phrase' : 'auto' })
}
function setCount(event: Event) {
  const input = event.target as HTMLInputElement
  if (input.validity.valid && input.valueAsNumber !== count.value) {
    props.editor.setPrint({ lines: { fixed: input.valueAsNumber } })
  } else input.value = String(count.value)
}
const showWidth = computed(() => props.editor.layoutOptions?.columnWidthMm == null &&
  (props.editor.layoutOptions?.pagination === 'continuous' || !print.value.paper))
const draft = ref({ width: '', line_gap: '' })
const invalid = ref<Field>()
let timer: ReturnType<typeof setTimeout> | undefined
for (const key of ['width', 'line_gap'] as const) {
  watch(() => print.value[key], value => {
    draft.value[key] = value?.slice(0, -2) ?? ''
    if (invalid.value === key) invalid.value = undefined
  }, { immediate: true })
}
function toggle(key: string) {
  const current = print.value.hide
  const hide = current.includes(key) ? current.filter(k => k !== key) : [...current, key]
  props.editor.setPrint({ hide })
}
function apply(key: Field) {
  clearTimeout(timer)
  const text = draft.value[key].trim()
  const value = text ? text + 'mm' : undefined
  if (value && (!isLength(value) || (key === 'line_gap' && Number(text) < 0.1))) {
    invalid.value = key
    return
  }
  if (invalid.value === key) invalid.value = undefined
  if (value !== (print.value[key] ?? undefined)) {
    props.editor.setPrint({ [key]: value })
  }
}
function schedule(key: Field) {
  clearTimeout(timer)
  timer = setTimeout(() => apply(key), 350)
}
onBeforeUnmount(() => clearTimeout(timer))
</script>
<template>
  <section class="print-settings">
    <div class="dimensions">
      <label>分行
        <select :value="typeof print.lines === 'object' ? 'fixed' : print.lines ?? 'phrase'" @change="setLines">
          <option value="auto">自动排版</option>
          <option value="phrase">乐句排版</option>
          <option value="fixed">固定小节</option>
        </select>
      </label>
      <label v-if="typeof print.lines === 'object'">每行
        <input type="number" required min="1" max="65535" :value="count" aria-label="每行小节数"
          @change="setCount" @keydown.enter.prevent="setCount" />小节
      </label>
    </div>
    <div class="dimensions">
      <label>小节编号
        <select :value="interval ? (interval === 1 ? 'all' : 'every') : print.bar_numbers ?? 'system'" @change="setNumbers">
          <option value="system">每行开头</option>
          <option value="all">每个小节</option>
          <option value="every">指定间隔</option>
          <option value="off">不显示</option>
        </select>
      </label>
      <label v-if="interval && interval > 1">每
        <input type="number" min="2" max="65535" required aria-label="编号间隔" :value="interval"
          @change="setIntervalCount" @keydown.enter.prevent="setIntervalCount" />小节
      </label>
    </div>
    <div class="hidden-fields">
      <span>隐藏记号</span>
      <label v-for="(name, key) in names" :key="key">
        <input type="checkbox" :checked="print.hide.includes(key)" @change="toggle(key)" />{{ name }}
      </label>
    </div>
    <div class="dimensions">
      <label v-for="(name, key) in dimensions" v-show="key !== 'width' || showWidth" :key="key">
        {{ key === 'width' ? '指定宽度' : name }}
        <input v-model="draft[key]" placeholder="自动" inputmode="decimal" :aria-label="name + '（毫米）'"
          :aria-invalid="invalid === key" @input="schedule(key)" @blur="apply(key)"
          @keydown.enter.prevent="apply(key)" @keydown.esc="apply(key)" />mm
      </label>
    </div>
    <p v-if="invalid" role="alert">{{ invalid === 'line_gap' ? '线距应在 0.1 至 2000 毫米之间' : '宽度应大于 0 且不超过 2000 毫米' }}</p>
  </section>
</template>

<style scoped>
.print-settings {
  display: grid;
  gap: 8px;
  color: var(--nk-muted);
}
.print-settings div,
label {
  display: flex;
  gap: 6px;
  align-items: center;
  flex-wrap: wrap;
}
[role=alert] { color: var(--nk-danger); margin: 0; font-size: 13px }
.hidden-fields span,
.dimensions label:first-child {
  margin-right: 10px;
}
.hidden-fields label {
  color: var(--nk-text);
  min-height: 32px;
  padding: 0 5px;
  cursor: pointer;
}
input {
  accent-color: var(--nk-accent);
  margin: 0;
  font: inherit;
}
select,
.dimensions input {
  font: inherit;
  margin-left: 4px;
  padding: 6px 8px;
  border: 1px solid var(--nk-line);
  background: var(--nk-surface);
  color: var(--nk-text);
  border-radius: 6px;
}
.dimensions input { width: 68px }
@container (max-width:410px) {
  .hidden-fields span {
    width: 100%;
  }
  .hidden-fields label {
    padding: 0 2px;
  }
  .dimensions label:first-child {
    margin-right: 0;
  }
  .dimensions input {
    width: 56px;
  }
}
</style>
