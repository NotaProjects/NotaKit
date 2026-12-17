<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { symbolGroups } from '../symbols/palette'
import { categories } from './catalog'

const props = defineProps<{ current: string; symbols?: boolean; count?: number }>()
defineEmits<{ select: [name: string] }>()
const tabs = computed(() => props.symbols ? Object.keys(symbolGroups) : ['常用', '音符', '力度', ...Object.keys(categories)])
const row = ref<HTMLElement>()

function reveal() {
  const strip = row.value
  const active = strip?.querySelector<HTMLElement>('[aria-pressed=true]')
  if (!strip || !active) return
  const rect = strip.getBoundingClientRect()
  const button = active.getBoundingClientRect()
  if (button.left < rect.left || button.right > rect.right) {
    strip.scrollLeft += button.left - rect.left + (button.width - rect.width) / 2
  }
}
onMounted(reveal)
watch(() => props.current, reveal, { flush: 'post' })
</script>

<template>
  <div class="categories" role="group" aria-label="符号分类">
    <button v-if="!symbols && count !== undefined" class="used" type="button" aria-label="已用记号" :disabled="!count && current !== '已用'"
      :aria-pressed="current === '已用'" @click="$emit('select', '已用')">已用 {{ count }}</button>
    <div class="strip" ref="row">
    <button v-for="tab in tabs" :key="tab" type="button" :aria-label="tab" :aria-pressed="tab===current"
      @click="$emit('select', tab)">{{ tab === '谱号与小节' ? '小节' : tab === '谱表与声部' ? '声部' : tab.slice(0, 2) }}</button>
    </div>
  </div>
</template>

<style scoped>
.categories { display:flex; flex:none; gap:3px; margin:0 0 8px 38px; min-width:0 }
.strip { display:flex; gap:3px; overflow-x:auto; scrollbar-width:none; min-width:0 }
.categories .used { font-variant-numeric:tabular-nums }
.categories button { flex:none; padding:0 10px; height:36px }
@container (max-width:590px) {
  .categories { gap:2px; scrollbar-width:none }
  .categories .used { font-variant-numeric:tabular-nums }
.categories button { padding:0 8px; font-size:13px }
}
</style>
