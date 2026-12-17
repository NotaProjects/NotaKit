<script setup lang="ts">
import { RefreshCw } from '@lucide/vue'

defineProps<{ retryable?: boolean }>()
defineEmits<{ retry: [] }>()
</script>

<template>
  <span class="score-alert" role="alert">
    <slot />
    <button v-if="retryable" type="button" @mousedown.stop @click.stop="$emit('retry')">
      <RefreshCw :size="14" aria-hidden="true" />重试
    </button>
  </span>
</template>

<style scoped>
.score-alert {
  display: inline-flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 9px;
  font: 400 13px/1.5 system-ui, sans-serif;
  white-space: normal;
  vertical-align: middle;
}
.score-alert button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px 8px;
  border: 1px solid color-mix(in srgb, currentColor 16%, transparent);
  border-radius: 7px;
  background: transparent;
  color: inherit;
  font: inherit;
  white-space: nowrap;
  cursor: pointer;
}
.score-alert button:hover { background: color-mix(in srgb, currentColor 6%, transparent) }
.score-alert button:focus-visible { outline: 2px solid currentColor; outline-offset: 2px }
</style>
