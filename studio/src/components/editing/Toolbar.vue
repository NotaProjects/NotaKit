<script setup lang="ts">
import { CornerDownLeft, MousePointer2, Pencil, Redo2, Undo2 } from '@lucide/vue'
import { NotaGlyph, markLabels, shortcuts } from '@notakit/vue'
import { useStudio } from '../../composables/workspace'
import Lengths from './Lengths.vue'
import Transport from '../playback/Transport.vue'

const { editor, state, tool, tone, run } = useStudio()
const accidentals = ['flat', 'natural', 'sharp']
function accidental(value: number) {
  if (state.entering) editor.setInputAccidental(state.accidental === value ? null : value)
  else editor.setAccidental(value, value === 0)
}
</script>

<template>
  <div class="toolbar" role="toolbar" aria-label="录谱工具栏" @mousedown.prevent>
    <button aria-label="撤销" :title="'撤销 (' + shortcuts.undo + ')'" :disabled="!editor.canUndo" @click="run(editor.undo)"><Undo2 /></button>
    <button aria-label="重做" :title="'重做 (' + shortcuts.redo + ')'" :disabled="!editor.canRedo" @click="run(editor.redo)"><Redo2 /></button>
    <i />
    <button title="选择 (Esc)" aria-label="选择" :aria-pressed="!state.entering" @click="run(() => editor.setEntering(false))"><MousePointer2 /></button>
    <button title="切换录入 (N)" :aria-pressed="state.entering" @click="run(() => editor.setEntering(!state.entering))"><Pencil />录入</button>
    <i />
    <Lengths />
    <button aria-label="休止符" title="休止符 (0)" :disabled="state.chording" @click="run(editor.writeRest)">
      <NotaGlyph :size="38" :name="state.duration + 'Rest'" />
    </button>
    <button aria-label="叠加和弦音" :title="'叠加和弦音 (' + shortcuts.chord + ')'" :aria-pressed="state.chording"
      :disabled="!editor.canToggleChord" @click="run(() => editor.setChordMode(!state.chording))">
      <svg class="chord-icon" viewBox="0 0 24 24" fill="currentColor"><path d="M15 3h1.6v16H15z"/>
        <ellipse v-for="y in [10, 15, 20]" :key="y" cx="12" :cy="y" rx="4.5" ry="2.6" :transform="'rotate(-20 12 '+y+')'" /></svg>
    </button>
    <i />
    <button v-for="(name, i) in accidentals" :key="name" :title="markLabels[name]" :aria-label="markLabels[name]"
      :disabled="!editor.canWritePitch || (!state.entering && (!tone || state.selection.count > 1))"
      :aria-pressed="state.entering ? state.accidental === i-1 : tone?.alter === i-1 && (i!==1 || !!tone.natural)"
      @click="run(() => accidental(i-1))"><NotaGlyph :size="38" :name="name" /></button>
    <i />
    <button aria-label="延音线" title="延音线" :disabled="!tone || state.selection.count > 1"
      @click="run(() => editor.setMark('tie', [String(state.note!.pitches.indexOf(tone!))]))"><NotaGlyph name="tie" /></button>
    <button aria-label="圆滑线" title="圆滑线" :aria-pressed="state.linked" :disabled="!editor.canSlur" @click="run(editor.toggleSlur)">
      <NotaGlyph name="slur*" />
    </button>
    <button aria-label="连音组" title="连音组" @click="tool('tuplet')"><NotaGlyph name="tuplet" :size="30" /></button>
    <i />
    <button aria-label="在此小节后换行" title="在此小节后换行" :disabled="!state.note" @click="run(() => editor.setMark('lineBreak'))"><CornerDownLeft /></button>
    <Transport />
  </div>
</template>
