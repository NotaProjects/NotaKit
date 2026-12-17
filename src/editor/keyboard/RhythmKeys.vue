<script setup lang="ts">
import { allDurations, durations, type NotaEditorInstance } from '../api'
import ToolControl from '../controls/ToolControl.vue'
import DurationGlyph from '../controls/glyphs/DurationGlyph.vue'

const props = defineProps<{ editor: NotaEditorInstance; short?: boolean }>()
function shortcut(i: number) {
  if (props.editor.state.symbols) return
  const diff = allDurations.indexOf(durations[i]) - allDurations.indexOf(props.editor.state.duration)
  return diff === -1 ? '[' : diff === 1 ? ']' : undefined
}
const lengths = ['六十四分', '三十二分', '十六分', '八分', '四分', '二分', '全']
const keys = lengths.map((length, i) => ({ length, i }))
</script>

<template>
  <ToolControl
    v-for="{ length, i } in short ? keys.slice(1) : keys"
    :key="length"
    :label="length + '音符'"
    :shortcut="shortcut(i)"
    :aria-pressed="editor.state.symbols ? undefined : editor.state.duration === durations[i]"
    @click="editor.setDuration(durations[i])"
  >
    <DurationGlyph :value="durations[i]" />
  </ToolControl>
  <ToolControl
    label="附点"
    shortcut="."
    :disabled="!editor.canSetDotted"
    :aria-pressed="editor.state.dotted"
    @click="editor.setDotted(!editor.state.dotted)"
  >
    <svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="2.5" fill="currentColor" /></svg>
  </ToolControl>
</template>
