<script setup lang="ts">
import { computed, ref, watch } from 'vue'
const props = defineProps<{ kind: string; label: string }>()
defineEmits<{ submit: [] }>()
const model = defineModel<string>({ required: true })
const presets: Record<string, string[]> = {
  chord: ['C','Dm','Em','F','G','Am','Bdim','G7','Cmaj7','D7','Em7','Am7'],
  roman: ['I','ii','iii','IV','V','vi','vii°','V7','i','III','iv','VI','VII'],
  function: ['T','S','D','D7','t','s','d','K64'],
  figures: ['6','6,4','7','6,5','4,3','4,2','2'],
  label: Array.from({ length: 20 }, (_, i) => String.fromCharCode(0x2460 + i)),
}
const list = computed(() => presets[props.kind])
const custom = ref(false)
watch(() => props.kind, () => { custom.value = !!model.value && !list.value?.includes(model.value) }, { immediate:true })
function choose(event: Event) {
  const value = (event.target as HTMLSelectElement).value
  custom.value = value === '__custom__'
  model.value = custom.value ? '' : value
}
</script>
<template>
  <select v-if="list && !custom" :aria-label="label" :value="model" @change="choose">
    <option v-if="!model" value="" disabled>请选择</option>
    <option v-for="v in list" :key="v" :value="v">{{ v }}</option>
    <option value="__custom__">自定义…</option>
  </select>
  <template v-else>
    <input @keydown.enter="$emit('submit')" v-model="model" :aria-label="label" :placeholder="label" required />
    <button v-if="list" type="button" @click="custom = false; model = list[0]">常用</button>
  </template>
</template>
