<script setup lang="ts">
import { computed } from 'vue'
import { ChevronLeft, ChevronRight } from '@lucide/vue'
import { chordTone, useNotaPanels, pitchName, type ToolbarPage, type NotaEditorInstance } from '../api'
import ToolControl from '../controls/ToolControl.vue'
import RhythmKeys from './RhythmKeys.vue'
import RestKey from './RestKey.vue'
import QuickMarks from '../controls/toolbar/QuickMarks.vue'
import RhythmNoteKey from '../controls/glyphs/RhythmNoteKey.vue'
import NoteEdits from '../controls/toolbar/NoteEdits.vue'

const props = defineProps<{ editor: NotaEditorInstance; numeric: boolean }>()
defineEmits<{ page: [ToolbarPage] }>()
const { keys: tools } = useNotaPanels(props.editor).tools
const first = computed(() => props.editor.state.firstPitch)
const keys = computed(() => props.editor.state.pitchKeys)
const alter = computed({
  get: () => props.editor.state.accidental,
  set: value => props.editor.setInputAccidental(value),
})
const unpitched = computed(() => props.editor.state.symbols || props.editor.state.single)
const pitches = computed(() => keys.value.map(key => {
  const { state } = props.editor
  const { note } = state
  const pressed = state.chording ? !!chordTone(note?.pitches, key.pitch) : undefined
  const name = props.numeric ? key.label + ' · ' + pitchName(key.pitch) : key.label
  let action = note && !state.entering ? '改为 ' : '插入 '
  if (state.chording && note?.pitches.length) {
    action = pressed ? note.pitches.length > 1 ? '移除 ' : '已选 ' : '叠加 '
  }
  return { ...key, pressed, hint: unpitched.value ? '当前谱式不输入音高' : action + name }
}))
</script>

<template>
  <div v-if="editor.state.symbols" class="nk-register">
    <ToolControl label="光标左移" shortcut="←" :disabled="!editor.state.symbolCursor"
      @click="editor.moveSymbol((editor.state.symbolCursor ?? 0) - 1)"><ChevronLeft /></ToolControl>
    <ToolControl label="光标右移" shortcut="→" :disabled="editor.state.symbolCursor === editor.state.symbolCount"
      @click="editor.moveSymbol((editor.state.symbolCursor ?? 0) + 1)"><ChevronRight /></ToolControl>
  </div>
  <div v-else class="nk-register">
    <ToolControl visible-label label="降八度" hint="将接下来输入的音降低一个八度" :disabled="unpitched || first < 7" @click="editor.shiftOctave(-1)">降八度</ToolControl>
    <span class="nk-range" :class="{ muted: unpitched }">{{ pitchName(keys[0].pitch) }}–{{ pitchName(keys[6].pitch) }}</span>
    <ToolControl visible-label label="升八度" hint="将接下来输入的音升高一个八度" :disabled="unpitched || first + 7 > 56" @click="editor.shiftOctave(1)">升八度</ToolControl>
  </div>
  <div class="nk-rhythm">
    <RhythmKeys :editor="editor" short />
    <RestKey :editor="editor" :numeric="numeric" />
  </div>
  <div class="nk-edits">
    <NoteEdits
      v-model:alter="alter"
      @page="$emit('page', $event)"
      expanded
      :editor="editor"
    />
    <QuickMarks :tools="tools" :editor="editor" @page="$emit('page', $event)" />
  </div>
  <div class="nk-pitches" :class="{ 'nk-altered': !numeric && keys.some(key => key.symbol) }">
    <ToolControl
      v-for="({ pitch, label, symbol, main, pressed, hint }, i) in pitches"
      :key="i"
      :label="label" :disabled="unpitched"
      :shortcut="unpitched ? undefined : (editor.state.note || editor.state.entering || editor.state.chording ? '' : 'N → ') + (numeric ? i + 1 : pitch.step)"
      :aria-pressed="pressed" :hint="hint"
      @click="editor.writePitch(pitch)"
    >
      <span><span v-if="symbol" class="nk-alter">{{ symbol }}</span>{{ main }}<small v-if="!numeric">{{ pitch.octave }}</small></span>
    </ToolControl>
    <RhythmNoteKey :numeric="numeric" :editor="editor" />
  </div>
</template>
