<script setup lang="ts">
import { dynamicsGlyph } from '../../api'
import { computed } from 'vue'
const props = defineProps<{ value: string; compact?: boolean }>()
const width = computed(() => props.compact && props.value.length <= 2 ? 32 : 50)
// Bravura 的 p、f 左端伸出字宽。按墨迹范围居中，避免偏向按钮左侧。
const offset = computed(() => props.value.startsWith('f') ? 2.25 : props.value.startsWith('p') ? 1.4 : 0)
const baseline = computed(() => props.value.includes('f') ? 21.5 : 19)
</script>

<template>
  <svg class="nk-dynamic" aria-hidden="true" :viewBox="`0 0 ${width} 34`">
    <text :x="width / 2 + offset" :y="baseline" text-anchor="middle" font-family="Bravura" :font-size="value === 'pppp' ? 28 : 32">{{ dynamicsGlyph(value) }}</text>
  </svg>
</template>

<style scoped>
.nk-editor button > svg.nk-dynamic { width:50px; max-width:100%; height:34px; min-width:0; fill:currentColor; stroke:none }
</style>
