<script setup lang="ts">
import { ref } from 'vue'
import { NotaPanel, type ToolRequest } from '@notakit/vue'
import { previews, useStudio } from '../../composables/workspace'
import ModePicker from './ModePicker.vue'

const { editor, settings } = useStudio()
const props = defineProps<{ initial: NonNullable<ToolRequest['settingsSection']> }>()
const emit = defineEmits<{ close: [] }>()
const section = ref(props.initial)
const sections = {
  display: '页面与谱式', header: '谱头', fonts: '字体', key: '调号', time: '拍号', clef: '谱号',
}
</script>

<template>
  <div class="score-settings">
    <nav aria-label="设置分类">
      <button v-for="(label, key) in sections" :key="key" :aria-pressed="section === key" @click="section = key">
        {{ label }}
      </button>
    </nav>
    <div class="content">
      <ModePicker v-if="section === 'display'" :mode="editor.mode" @select="editor.setMode" />
      <NotaPanel :editor="editor" :request="{ kind: 'display', settingsSection: section }" hide-modes @close="emit('close')" />
      <label v-if="section === 'display'" class="preview">
        默认预览
        <select v-model="settings.defaultPreview" aria-label="默认预览">
          <option v-for="(name, key) in previews" :key="key" :value="key">{{ name }}</option>
        </select>
        <small>仅保存在本机，打开乐谱时生效</small>
      </label>
    </div>
  </div>
</template>

<style scoped>
.score-settings { display: grid; grid-template-columns: 132px 1fr; min-height: min(356px, 68dvh) }
.score-settings nav { display: flex; align-items: stretch; flex-direction: column; background: var(--desk); padding: 10px 8px; gap: 3px; border-right: 1px solid var(--border) }
nav button { justify-content: start; padding-inline: 14px; height: 35px }
.content { min-width: 0; padding: 8px; max-height: 70dvh; overflow: auto; scrollbar-width: thin }
.modes { margin: 8px 12px 4px }
.preview { display: flex; align-items: center; gap: 12px; margin: 0 18px 8px; padding-top: 10px; border-top: 1px solid var(--border); color: var(--muted) }
.preview select { color: var(--text); min-width: 146px }
</style>
