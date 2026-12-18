<script setup lang="ts">
import { Baseline, Metronome, SquareDashed, UsersRound, Piano } from '@lucide/vue'
import { markGroups, type KeyboardTool, type NotaEditorInstance } from '../../api'
import ToolControl from '../ToolControl.vue'
import TupletIcon from '../glyphs/TupletIcon.vue'
import DynamicGlyph from '../glyphs/DynamicGlyph.vue'
import { dynamicMeanings } from '../../marks/meanings'

defineProps<{ editor: NotaEditorInstance; tools: readonly KeyboardTool[] }>()
defineEmits<{ page: [KeyboardTool] }>()
const labels = { ...markGroups, lyrics: '歌词', tuplet: '连音组', finger: '指法' }
const glyphs = { playing: '\uE4C0', repeats: '\uE040', bars: '\uE030', rhythm: '\uE1D7' }
const icons = { lyrics: Baseline, tempo: Metronome, blanks: SquareDashed, voices: UsersRound, harmony: Piano }
</script>

<template>
  <ToolControl v-for="tool in tools" :key="tool" :label="labels[tool]"
    :class="{ 'nk-picker': tool !== 'lyrics' }" :aria-pressed="tool === 'dynamic' ? !!editor.state.note?.dynamic : undefined"
    :hint="tool === 'dynamic' ? (editor.state.note?.dynamic ? dynamicMeanings[editor.state.note.dynamic] : '选择力度') : undefined"
    :disabled="editor.state.symbols && ['lyrics','tuplet','blanks','finger'].includes(tool)" @click="$emit('page', tool)">
    <DynamicGlyph v-if="tool === 'dynamic'" :value="editor.state.note?.dynamic ?? 'fp'" compact />
    <TupletIcon v-else-if="tool === 'tuplet'" :count="3" />
    <svg v-else-if="tool === 'finger'" viewBox="0 0 22 22" aria-hidden="true">
      <circle cx="11" cy="11" r="9.5" fill="none" stroke="currentColor" stroke-width="1.6" />
      <text x="11" y="15.5" text-anchor="middle" font-size="13" font-weight="600" fill="currentColor">1</text>
    </svg>
    <svg v-else-if="tool === 'notes'" class="glyph" viewBox="0 0 30 36" aria-hidden="true">
      <g font-size="29" text-anchor="middle">
        <text x="8" y="23">&#xE0A4;</text>
        <text x="21" y="23">&#xE0DB;</text>
        <path d="M25 23V6" stroke="currentColor" stroke-width="1.3" />
      </g>
    </svg>
    <svg v-else-if="tool === 'playing' || tool === 'repeats' || tool === 'bars' || tool === 'rhythm'"
      class="glyph" viewBox="0 0 30 36" aria-hidden="true">
      <text x="15" :y="tool === 'playing' ? 23 : tool === 'rhythm' ? 26 : 29" text-anchor="middle" font-size="22">{{ glyphs[tool] }}</text>
    </svg>
    <component v-else :is="icons[tool]" />
  </ToolControl>
</template>
