<script setup lang="ts">
defineProps<{ preview?: boolean }>()
</script>

<template>
  <svg class="chord-icon" :viewBox="preview ? '0 3 26 28' : '0 0 28 34'" aria-hidden="true" fill="currentColor">
    <g font-family="Bravura" font-size="21" text-anchor="middle" :transform="preview ? 'translate(-7 0)' : undefined">
      <text x="14" y="26">&#xE1D5;</text>
      <text v-for="y in [13, 19.5]" :key="y" x="14" :y="y">&#xE0A4;</text>
    </g>
    <path v-if="preview" d="M15 13a6 6 0 0 1 0 8m4-12a11 11 0 0 1 0 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
  </svg>
</template>
