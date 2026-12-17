<script setup lang="ts">
import { useStudio } from '../composables/workspace'
const props = defineProps<{ side: 'left' | 'right' }>()
const { settings } = useStudio()
const left = props.side === 'left'
const field = left ? 'leftWidth' : 'rightWidth'
function resize(value: number) {
  settings[field] = Math.max(left ? 190 : 255, Math.min(420, innerWidth * 0.36, value))
}
let x = 0, start = 0
function drag(e: PointerEvent) {
  x = e.clientX
  start = settings[field]
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}
function move(e: PointerEvent) {
  if ((e.currentTarget as HTMLElement).hasPointerCapture(e.pointerId)) resize(start + (left ? 1 : -1) * (e.clientX - x))
}
</script>
<template>
  <div class="divider" role="separator" tabindex="0" aria-orientation="vertical" :aria-valuenow="settings[field]"
    :aria-label="left ? '调整符号库宽度' : '调整属性宽度'" @pointerdown.prevent="drag" @pointermove="move"
    @keydown.left.prevent="resize(settings[field] + (left ? -10 : 10))"
    @keydown.right.prevent="resize(settings[field] + (left ? 10 : -10))" @dblclick="resize(left ? 216 : 276)" />
</template>
