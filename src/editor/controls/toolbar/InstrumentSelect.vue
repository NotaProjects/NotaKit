<script setup lang="ts">
import { instruments } from '../../api'
defineProps<{ value?: string; fallback: string }>()
defineEmits<{ choose: [value: string] }>()
const groups = Array.from(new Set(instruments.map(item => item.category)), group =>
  [group, instruments.filter(item => item.category === group)] as const)
</script>

<template>
  <select :value="value ?? ''" @change="$emit('choose', ($event.target as HTMLSelectElement).value)">
    <option value="">{{ fallback }}</option>
    <option v-if="value && !instruments.some(item => item.id === value)" :value="value">{{ value }}</option>
    <optgroup v-for="[group, items] in groups" :key="group" :label="group">
      <option v-for="item in items" :key="item.id" :value="item.id">{{ item.name }}</option>
    </optgroup>
  </select>
</template>
