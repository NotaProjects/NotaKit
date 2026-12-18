<script setup lang="ts">
import { NotaPanel } from '@notakit/vue'
import { useStudio } from '../../composables/workspace'
import ModePicker from './ModePicker.vue'
import ScorePreview from './ScorePreview.vue'

const { editor, section, tool, openSettings, run } = useStudio()
const sections = { display: '页面与谱式', header: '谱头', fonts: '字体' }
</script>

<template>
  <div class="scroll score-settings" aria-label="全谱设置">
    <h2>全谱<small>{{ editor.state.barCount }} 小节</small></h2>
    <template v-for="(label, id) in sections" :key="id">
      <button class="section-title" :aria-expanded="section === id" @click="openSettings(section === id ? 'overview' : id)">{{ label }}<span>{{ section === id ? '⌄' : '›' }}</span></button>
      <template v-if="id === section">
        <ModePicker v-if="id === 'display'" :mode="editor.mode" @select="run(() => editor.setScoreMode($event))" />
        <ScorePreview v-if="id === 'fonts'" />
        <NotaPanel v-else :editor="editor" :request="{ kind: 'display', settingsSection: id }" hide-modes />
      </template>
    </template>
    <h3>谱首</h3>
    <div class="pair">
      <button @click="tool('key')">调号 {{ editor.getSignature().header.key }}</button>
      <button @click="tool('time')">拍号 {{ editor.getSignature().header.time || '自由' }}</button>
      <button @click="tool('clef')">谱号</button>
    </div>
    <div class="pair"><button @click="tool('voices')">谱表与声部</button></div>
  </div>
</template>

<style scoped>
.section-title { width:100%; height:36px; padding:0 13px; border-radius:0; background:#2b3340; justify-content:space-between; font-weight:600; margin-top:2px }
.modes { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); margin:10px 8px 0 }
.modes :deep(button) { padding:0 3px; gap:4px; font-size:13px }
.modes :deep(svg) { max-width:30px }
.score-settings :deep(.view-options > div:last-child) { display:none }
.score-settings :deep(.view-options > div) { flex-wrap:wrap }
.score-settings :deep(.header-settings) { grid-template-columns:minmax(0,1fr) }
</style>
