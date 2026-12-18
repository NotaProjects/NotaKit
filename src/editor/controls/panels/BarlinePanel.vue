<script setup lang="ts">
import { computed, ref } from 'vue'
import type { NotaEditorInstance } from '../../api'
import { labels } from '../../marks/catalog'
import ToolControl from '../ToolControl.vue'
import BlankMeasures from './BlankMeasures.vue'
import { Trash2 } from '@lucide/vue'

const props = defineProps<{ editor: NotaEditorInstance; at: number; bar: number; before?: boolean }>()
const emit = defineEmits<{ close: [] }>()
const line = computed(() => props.editor.getBarline(props.bar, props.before))
const types: Record<string, string> = {
  '|': '\uE030',
  '||': '\uE031',
  '|]': '\uE032',
  '|:': '\uE040',
  ':|': '\uE041',
  ':|:': '\uE042',
}
const error = ref('')
function setNumber(event: Event) {
  const input = event.target as HTMLInputElement
  if (!props.editor.setBarNumber(props.bar, input.value)) {
    input.value = props.editor.getBarNumber(props.bar)
    error.value = props.editor.state.notice
  } else error.value = ''
}
const repeat = computed(() => props.editor.currentRepeat(props.bar, props.at))
function editRepeat(action: 'expand' | 'remove') {
  if (props.editor.editRepeat(action, props.bar, props.at)) emit('close')
  else error.value = props.editor.state.notice
}
function change(value: string) {
  try {
    props.editor.setBarline(props.bar, value, props.before)
    emit('close')
  } catch (e) {
    error.value = (e as Error).message
  }
}
function select() {
  props.editor.selectMeasure(props.bar, props.at)
  emit('close')
}
type Resize = 'before' | 'after' | 'delete'
const pending = ref<{ action: Resize; preview: string; relative: boolean }>()
function resize(action: Resize, policy?: 'relative' | 'expand') {
  const preview = props.editor.previewMeasure(props.bar, action)
  if (policy && pending.value?.preview !== JSON.stringify(preview)) {
    pending.value = undefined
    error.value = '乐谱已变化，请重新选择操作。'
    return
  }
  pending.value = undefined
  if (!policy && preview?.affected.length) {
    pending.value = { action, preview: JSON.stringify(preview), relative: preview.policies.includes('relative') }
    error.value = '操作会改变重复来源，请选择如何处理。'
    return
  }
  if (!props.editor.editMeasure(props.bar, action, props.at, policy)) {
    error.value = props.editor.state.notice
    return
  }
  emit('close')
}
</script>

<template>
  <div class="nk-switch-head">
    <strong>第 {{ bar + 1 }} 小节</strong>
    <button class="pick" @click="select">选中本小节</button>
    <ToolControl v-if="line" label="删除小节线" @click="change('')"><Trash2 /></ToolControl>
  </div>
  <label class="printed-number">印刷小节号
    <input :key="bar" :value="editor.getBarNumber(bar)" placeholder="不显示" @change="setNumber"
      @keydown.enter.prevent="!$event.isComposing && ($event.target as HTMLInputElement).blur()" />
  </label>
  <div class="bar-types" v-if="!before">
    <ToolControl
      v-for="(glyph, type) in types"
      :key="type"
      :label="labels[type]"
      :aria-pressed="line === type"
      @click="change(type)"
    >
      <svg viewBox="0 0 42 38" aria-hidden="true">
        <text x="21" y="33" text-anchor="middle" font-size="28" font-family="Bravura">{{ glyph }}</text>
      </svg>
      {{ type === ':|:' ? '双向反复' : labels[type] }}
    </ToolControl>
  </div>
  <BlankMeasures :editor="editor" :bar="bar" @done="emit('close')" />
  <div class="measure-actions">
    <button v-if="repeat" @click="editRepeat('expand')">展开为音符</button>
    <button v-if="repeat?.group" @click="editRepeat('remove')">移除整组重复并保留空小节</button>
    <button @click="resize('before')">前插小节</button>
    <button @click="resize('after')">后插小节</button>
    <button @click="resize('delete')">删除本小节</button>
  </div>
  <div v-if="pending" class="measure-actions">
    <button @click="resize(pending.action, 'expand')">先展开受影响的重复</button>
    <button v-if="pending.relative" @click="resize(pending.action, 'relative')">保留相对引用</button>
    <button @click="pending = undefined; error = ''">取消</button>
  </div>
  <p role="alert" v-if="error">{{ error }}</p>
</template>

<style scoped>
.printed-number { display:flex; align-items:center; gap:8px; margin:0 0 8px; font-size:13px }
.printed-number input { width:8em; height:34px; padding:0 8px; border:1px solid var(--nk-line); border-radius:6px; background:var(--nk-surface); color:var(--nk-text); font:inherit }
.measure-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 6px;
  margin-top: 8px;
}
.pick {
  margin-left: auto;
  color: var(--nk-accent);
  background: var(--nk-accent-soft);
}
.bar-types {
  display: grid;
  grid-template-columns: repeat(6, minmax(0, 1fr));
  gap: 5px;
}
.bar-types :deep(button) {
  height: 68px;
  gap: 0;
  padding: 5px 2px 8px;
  display: flex;
  flex-direction: column;
  background: var(--nk-surface);
  font-size: 12px;
}
.bar-types :deep(button svg) {
  width: 42px;
  height: 38px;
  fill: currentColor;
}
@container (max-width:540px) {
  .bar-types {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}
</style>
