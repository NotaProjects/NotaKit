<script setup lang="ts">
defineProps<{ count: number }>()
</script>
<template>
  <svg viewBox="0 0 40 28" class="nk-tuplet-icon" aria-hidden="true">
    <path d="M2 20 V12 H12 M28 12 H38 V20" fill="none" stroke="currentColor" stroke-width="1.7"/>
    <text x="20" y="18" text-anchor="middle" fill="currentColor" font-family="Bravura" font-size="32">{{ String.fromCharCode(0xe880 + count) }}</text>
  </svg>
</template>
