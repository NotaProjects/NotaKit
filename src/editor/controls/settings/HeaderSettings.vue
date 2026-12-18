<script setup lang="ts">
import { computed } from 'vue'
import type { NotaEditorInstance } from '../../api'

const props = defineProps<{ editor: NotaEditorInstance }>()
const fields = { title: '标题', subtitle: '副标题', lyricist: '作词', composer: '作曲', arranger: '编曲', credit: '其他署名' }
const header = computed(() => props.editor.getHeader())
const visible = computed({
  get: () => !props.editor.state.print.hide.includes('header'),
  set(value) {
    const { hide } = props.editor.state.print
    props.editor.setPrint({ hide: value ? hide.filter(k => k !== 'header') : [...hide, 'header'] })
  },
})
function revert(event: KeyboardEvent, value?: string | null) {
  event.stopPropagation()
  const field = event.target as HTMLInputElement
  field.value = value ?? ''
  field.blur()
  props.editor.focus()
}
function save(key: keyof typeof fields, event: Event) {
  const input = event.target as HTMLInputElement
  const value = input.value.trim()
  input.value = value
  if (value !== (header.value[key] ?? '')) props.editor.setHeader({ [key]: value || null })
}
</script>

<template>
  <section class="header-settings">
    <div>
      <label><input v-model="visible" type="checkbox" role="switch" />显示谱头</label>
      <small>{{ visible ? '留空的项目不会显示' : '已隐藏，内容仍会保留' }}</small>
    </div>
    <label v-for="(name, key) in fields" :key="key">
      {{ name }}
      <input type="text" :value="header[key] ?? ''" @change="save(key, $event)"
        @keydown.esc="!$event.isComposing && revert($event, header[key])"
        @keydown.enter="!$event.isComposing && ($event.target as HTMLInputElement).blur()" />
    </label>
  </section>
</template>

<style scoped>
.header-settings {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px 20px;
  margin-top: 10px;
  color: var(--nk-muted);
}
.header-settings div, label { display: flex; align-items: center; gap: 8px }
.header-settings div { grid-column: 1 / -1; flex-wrap: wrap }
.header-settings div label { color: var(--nk-text); cursor: pointer; min-height: 32px }
input { margin: 0; accent-color: var(--nk-accent) }
input[role=switch] {
  appearance: none;
  width: 32px;
  height: 18px;
  padding: 2px;
  border-radius: 10px;
  background: var(--nk-muted);
  cursor: pointer;
}
input[role=switch]::before {
  content: '';
  display: block;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: white;
}
input[role=switch]:checked { background: var(--nk-accent) }
input[role=switch]:checked::before { transform: translateX(14px) }
input[type=text] {
  width: 100%;
  min-width: 0;
  box-sizing: border-box;
  padding: 7px 9px;
  font: inherit;
  color: var(--nk-text);
  background: var(--nk-surface);
  border: 1px solid var(--nk-line);
  border-radius: 6px;
}
.header-settings > label { display: grid; grid-template-columns: 4em minmax(0, 1fr) }
@container (max-width: 540px) {
  .header-settings { grid-template-columns: minmax(0, 1fr) }
}
</style>
