<script setup lang="ts">
import ThemeColor from './ThemeColor.vue'
import { markGroups, type EditorMode, type KeyboardTool, type PanelMode } from '@notakit/vue'

defineProps<{ mode: EditorMode }>()
defineEmits<{ mode: [value: EditorMode] }>()
const theme = defineModel<string>('theme', { required: true })
const panelMode = defineModel<PanelMode>('panelMode', { required: true })
const inputMode = defineModel<'keyboard' | 'compact'>('inputMode', { required: true })
const hideHeader = defineModel<boolean>('hideHeader', { required: true })
const hideModes = defineModel<boolean>('hideModes', { required: true })
const tools = defineModel<KeyboardTool[]>('tools', { required: true })
const labels = { ...markGroups, lyrics: '歌词', tuplet: '连音组', finger: '指法' }
function assign(index: number, event: Event) {
  const next = [...tools.value]
  const value = (event.target as HTMLSelectElement).value
  if (value) next[index] = value as KeyboardTool
  else next.splice(index, 1)
  tools.value = next
}
</script>

<template>
  <div class="settings" role="group" aria-label="接入选项">
    <label>输入方式
      <select v-model="inputMode"><option value="compact">工具栏</option><option value="keyboard">软键盘</option></select>
    </label>
    <div class="theme-field">界面配色<ThemeColor v-model="theme" /></div>
    <label>面板显示方式
      <select v-model="panelMode">
        <option value="auto">自动</option><option value="inline">嵌入</option><option value="floating">浮动</option>
      </select>
    </label>
    <label>当前谱式
      <select :value="mode" @change="$emit('mode', ($event.target as HTMLSelectElement).value as EditorMode)">
        <option value="staff">五线谱</option><option value="jianpu">简谱</option><option value="mixed">简五对照</option>
        <option value="single">单线谱</option><option value="symbols">无谱线</option>
      </select>
    </label>
    <label class="check"><input type="checkbox" v-model="hideHeader" />临时隐藏谱头</label>
    <label class="check"><input type="checkbox" v-model="hideModes" />隐藏内置谱式切换</label>
    <div v-if="inputMode === 'keyboard'" class="slots">
      固定软键盘快捷位
      <div>
        <select v-for="i in 3" :key="i" :value="tools[i-1] ?? ''" :aria-label="'快捷位 ' + i"
          :disabled="i > tools.length + 1" @change="assign(i-1, $event)">
          <option value="">不固定</option>
          <option v-for="(label, key) in labels" :key="key" :value="key"
            :disabled="tools.includes(key) && tools[i-1] !== key">{{ label }}</option>
        </select>
      </div>
    </div>
  </div>
</template>

<style scoped>
.settings { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; align-content: start; }
.settings label, .theme-field { display: grid; gap: 5px; }
.settings .check { display: flex; align-items: center; grid-column: 1 / -1; }
.slots { grid-column: 1 / -1; }
.slots div { display: flex; gap: 4px; margin-top: 5px; }
select { width: 100%; min-width: 0; font: inherit; background: white; color: inherit; border: 1px solid var(--nk-line); padding: 6px; border-radius: 5px; }
</style>
