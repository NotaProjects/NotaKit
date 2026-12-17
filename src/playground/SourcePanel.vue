<script setup lang="ts">
import { syntaxSamples as drafts } from './samples'
import { shortcuts } from '../editor/keyboard/shortcuts'
import ToolControl from '../editor/controls/ToolControl.vue'
import { ref, watch } from 'vue'
import { parseSource, playOrder, SourceError } from '../notation'

const props = defineProps<{ source: string }>()
const emit = defineEmits<{ apply: [value: string]; close: [] }>()
const draft = ref(props.source)
const field = ref<HTMLTextAreaElement>()
const message = ref('')
const order = ref('')
function clearFeedback() {
  message.value = ''
  order.value = ''
}
function showOrder(value: string) {
  const score = parseSource(value)
  const route = playOrder(score)
  order.value = route.some((n, i) => n !== i + 1) ? route.join(' → ') : ''
  message.value = ''
}
function sample(e: Event) {
  const select = e.target as HTMLSelectElement
  draft.value = drafts[select.value as keyof typeof drafts]
  select.value = ''
  apply()
}
function apply() {
  try {
    showOrder(draft.value)
    emit('apply', draft.value)
  } catch (e) {
    message.value = (e as Error).message
    if (e instanceof SourceError) {
      field.value?.focus()
      field.value?.setSelectionRange(e.offset, e.offset + 1)
    }
  }
}
watch(
  () => props.source,
  (value, previous) => {
    if (draft.value !== previous && draft.value !== value) return
    draft.value = value
    try {
      showOrder(value)
    } catch (e) {
      message.value = (e as Error).message
    }
  }
)
</script>

<template>
  <section aria-label="NotaScript" class="source-panel">
    <div>
      <strong>NotaScript</strong>
      <select aria-label="谱码示例" @change="sample">
        <option value="" disabled selected>选择示例</option>
        <option v-for="(_, key) in drafts" :key="key">{{ key }}</option>
      </select>
      <button @click="emit('close')">收起</button>
      <ToolControl class="apply" label="应用谱码" :shortcut="shortcuts.apply" @click="apply">应用谱码</ToolControl>
    </div>
    <textarea
      ref="field"
      aria-label="谱码内容"
      v-model="draft"
      rows="4"
      spellcheck="false"
      @input="clearFeedback"
      @keydown.ctrl.enter.prevent="apply"
      @keydown.meta.enter.prevent="apply"
    />
    <p v-if="message" role="alert">{{ message }}</p>
    <p v-else-if="order">演奏顺序　{{ order }}</p>
  </section>
</template>

<style scoped>
.source-panel {
  padding: 14px;
  border: 1px solid var(--nk-line);
  border-radius: 12px;
  margin-bottom: 20px;
  background: var(--nk-surface);
}
.source-panel div {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 10px;
}
strong {
  margin-right: auto;
}
textarea {
  width: 100%;
  box-sizing: border-box;
  padding: 10px;
  resize: vertical;
  font: 14px/1.65 monospace;
  background: var(--nk-raised);
}
textarea,
.source-panel :deep(button),
select {
  border: 1px solid var(--nk-line);
  border-radius: 6px;
  color: var(--nk-text);
}
.source-panel :deep(button),
select {
  background: var(--nk-surface);
  padding: 7px 10px;
  cursor: pointer;
}
.source-panel :deep(.apply) {
  background: var(--nk-accent);
  color: white;
  border-color: var(--nk-accent);
}
p {
  margin: 8px 0 0;
  font-size: 14px;
  overflow-wrap: anywhere;
}
[role='alert'] {
  color: var(--nk-danger);
}
@media print {
  .source-panel {
    display: none;
  }
}
</style>
