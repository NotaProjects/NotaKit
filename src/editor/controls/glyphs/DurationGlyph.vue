<script setup lang="ts">
import type { Duration } from '../../api'

defineProps<{ value: Duration }>()
const glyphs: Record<Duration, string> = {
  whole: '\uE1D2', half: '\uE1D3', quarter: '\uE1D5', eighth: '\uE1D7',
  '16th': '\uE1D9', '32nd': '\uE1DB', '64th': '\uE1DD', '128th': '\uE1DF',
}
const sizes: Partial<Record<Duration, number>> = { '32nd': 18, '64th': 18, '128th': 16 }
</script>

<template>
  <svg class="glyph" viewBox="0 0 30 36" aria-hidden="true">
    <text x="15" :y="value === 'whole' ? 18 : 27" :font-size="sizes[value] ?? 21" text-anchor="middle">{{ glyphs[value] }}</text>
  </svg>
</template>
