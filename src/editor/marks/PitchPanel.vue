<script setup lang="ts">
import { pitchName, useNotaPanels, type NotaEditorInstance } from '../api'
import { computed } from 'vue'
import { X } from '@lucide/vue'
import NoteheadKeys from './NoteheadKeys.vue'
import ToolControl from '../controls/ToolControl.vue'
import DurationGlyph from '../controls/glyphs/DurationGlyph.vue'
const props = defineProps<{ editor: NotaEditorInstance }>()
const { remember } = useNotaPanels(props.editor).tools
const pitches = computed(() => props.editor.state.note?.pitches ?? [])
const part = computed(() => {
  const selected = pitches.value.findIndex(p => p.id === props.editor.state.tone)
  return selected >= 0 ? selected : pitches.value.length - 1
})
const signs = [
  { label: '重降', value: -2, glyph: '\uE264' },
  { label: '降', value: -1, glyph: '\uE260' },
  { label: '还原', value: 0, glyph: '\uE261' },
  { label: '升', value: 1, glyph: '\uE262' },
  { label: '重升', value: 2, glyph: '\uE263' },
]
function alter(value: number) {
  const pitch = pitches.value[part.value]
  if (!pitch) return
  if (props.editor.setAccidental(value, true)) remember('notes')
}
function duration(value: '64th' | '128th') {
  if (props.editor.setDuration(value, false)) remember('notes')
}
function remove(index: number) {
  if (pitches.value.length < 2) return
  if (props.editor.deleteTone(index)) remember('notes')
}
</script>
<template>
  <section class="pitch-options">
    <div class="tones" v-if="pitches.length">
      <span>当前音</span>
      <div class="tone" v-for="(p, i) in pitches" :key="i">
        <button type="button" :aria-label="'选择和弦音 ' + pitchName(p)" :aria-pressed="part === i"
          @click="editor.select(editor.state.selected, false, p.id)">
          {{ pitchName(p) }}
        </button>
        <ToolControl v-if="pitches.length > 1" :label="'删除和弦音 ' + pitchName(p)" @click="remove(i)"><X /></ToolControl>
      </div>
    </div>
    <div class="alterations">
      <ToolControl
        v-for="s in signs"
        :key="s.value"
        :label="s.label"
        :disabled="!pitches.length"
        :aria-pressed="pitches[part]?.alter === s.value"
        @click="alter(s.value)"
      >
        <svg viewBox="0 0 30 34" aria-hidden="true">
          <text x="15" y="18" font-family="Bravura" font-size="24" text-anchor="middle" fill="currentColor">
            {{ s.glyph }}
          </text>
        </svg>
      </ToolControl>
      <span class="divider" aria-hidden="true" />
      <ToolControl label="六十四分音符" :aria-pressed="editor.state.duration === '64th'" @click="duration('64th')">
        <DurationGlyph value="64th" />
      </ToolControl>
      <ToolControl label="一百二十八分音符" :aria-pressed="editor.state.duration === '128th'" @click="duration('128th')">
        <DurationGlyph value="128th" />
      </ToolControl>
    </div>
    <NoteheadKeys :editor="editor" :pitch="pitches[part]" />
  </section>
</template>
<style scoped>
.pitch-options {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 8px;
  font-size: 13px;
  color: var(--nk-muted);
}
.pitch-options > div,
.tone {
  display: flex;
  align-items: center;
  gap: 5px;
}
.pitch-options :deep(button) {
  background: var(--nk-surface);
  min-width: 0;
  color: var(--nk-text);
  font-weight: 600;
}
.tones {
  flex-wrap: wrap;
}
.tone {
  gap: 0;
  background: var(--nk-surface);
  border-radius: 6px;
}
.tone :deep(button:has(svg)) {
  padding: 0 6px;
  color: var(--nk-muted);
}
.alterations :deep(button) {
  width: 52px;
  padding: 0;
}
.divider {
  flex: 0 0 1px;
  height: 26px;
  margin-inline: 3px;
  background: var(--nk-line);
}
.alterations :deep(svg) {
  width: 30px;
  height: 34px;
}
</style>
