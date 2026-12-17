<script setup lang="ts">
import { computed } from 'vue'
import { allDurations, NotaGlyph, markLabels } from '@notakit/vue'
import { useStudio } from '../../composables/workspace'

const props = defineProps<{ compact?: boolean }>()
const { editor, state, run } = useStudio()
const values = allDurations.slice().reverse()
const selected = computed(() => state.entering || !state.note ? [] : state.selectedNotes)
const mixed = computed(() => selected.value.some(n => n.duration !== selected.value[0].duration))
const dots = computed(() => selected.value.some(n => n.dotted !== state.dotted) ? undefined : state.dotted)
</script>
<template>
  <div class="lengths" :class="{ segments: compact }">
    <button v-for="d in values" :key="d" :aria-label="markLabels[d+'Note']" :title="markLabels[d+'Note']"
      :aria-pressed="!mixed && state.duration === d" @click="run(() => editor.setDuration(d))">
      <NotaGlyph :size="compact ? 28 : 38" :name="d+'Note'" />
    </button>
  </div>
  <div v-if="compact" class="field"><span>附点</span><div class="segments">
    <button :disabled="mixed" :aria-pressed="dots === false" @click="run(() => editor.setDotted(false))">无</button>
    <button :disabled="mixed || !editor.canSetDotted" :aria-pressed="dots && !state.note?.doubleDot" aria-label="单附点"
      @click="run(() => editor.setDotted(true))">•</button>
    <button v-if="!state.entering && state.note" :aria-pressed="selected.every(n => n.doubleDot)"
      :disabled="!editor.canSetDotted || mixed" aria-label="复附点" @click="run(() => editor.setMark('doubleDot'))">••</button>
  </div></div>
  <button v-else title="附点 (.)" aria-label="附点" :disabled="mixed || !editor.canSetDotted" :aria-pressed="dots"
    @click="run(() => editor.setDotted(!dots))"><NotaGlyph name="dot" :size="38" /></button>
</template>
