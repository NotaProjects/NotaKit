<script setup lang="ts">
import { Pin } from '@lucide/vue'
import ToolControl from '../ToolControl.vue'
const pinned = defineModel<boolean>({ required: true })
</script>

<template>
  <ToolControl class="nk-pin" label="固定面板" :aria-pressed="pinned"
    :hint="pinned ? '取消固定，应用后收起面板' : '固定面板，应用后保持打开'" @click="pinned = !pinned">
    <Pin :fill="pinned ? 'currentColor' : 'none'" />
  </ToolControl>
</template>
