<script setup lang="ts">
import type { NotaEditorInstance } from '../../api'
import ToolControl from '../ToolControl.vue'
defineProps<{ editor: NotaEditorInstance; numeric: boolean }>()
</script>

<template>
  <ToolControl :label="editor.state.symbols ? '叉形音头' : '节奏音符'" :disabled="editor.state.chording" aria-keyshortcuts="X"
    :hint="editor.state.symbols ? '叉形音头' : editor.state.note && !editor.state.entering ? '改为节奏音符' : '插入节奏音符'"
    :shortcut="editor.state.symbols || editor.state.note || editor.state.entering || editor.state.measure ? 'X' : 'N → X'"
    @click="editor.writeRhythm()">
    <span v-if="numeric">X</span>
    <svg v-else class="glyph" viewBox="0 0 30 36" aria-hidden="true">
      <text x="15" :y="editor.state.symbols ? 18 : 26" font-size="28" text-anchor="middle">&#xE0A9;</text>
      <path v-if="!editor.state.symbols" d="M18.5 23V7" stroke="currentColor" style="stroke-width:1" />
    </svg>
  </ToolControl>
</template>

<style scoped>
span { font: 700 17px NotaTinos, serif }
</style>
