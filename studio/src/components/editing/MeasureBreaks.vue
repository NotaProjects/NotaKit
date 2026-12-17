<script setup lang="ts">
import { useStudio } from '../../composables/workspace'

const { state, breakAfter, canBreak, setBreak } = useStudio()
</script>

<template>
  <div class="field" v-if="canBreak || (breakAfter && breakAfter !== 'auto')">
    本节后
    <div role="group" aria-label="本节后排版" class="segments">
      <button :aria-pressed="breakAfter === 'auto'" @click="setBreak('auto')">自动</button>
      <button :aria-pressed="breakAfter === 'line'" :disabled="!canBreak" @click="setBreak('line')">换行</button>
      <button :aria-pressed="breakAfter === 'page'" :disabled="!canBreak || !state.print.paper" @click="setBreak('page')">分页</button>
    </div>
  </div>
</template>
