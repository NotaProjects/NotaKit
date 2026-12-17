<script setup lang="ts">
import { computed, ref } from 'vue'
import { minor, major } from '../../api'
const props=defineProps<{current:string;local:boolean}>()
const emit=defineEmits<{choose:[value:string]}>()
const small=ref(props.current.endsWith('m'))
const names=computed(()=> small.value ? minor : major)
const cancel=defineModel<boolean>('cancel')
const pretty=(key:string)=>key.replace('b','♭').replace('#','♯').replace('m','')
</script>

<template>
  <div class="scope">
    <button :aria-pressed="!small" @click="small=false">大调</button>
    <button :aria-pressed="small" @click="small=true">小调</button>
    <label v-if="local"><input type="checkbox" v-model="cancel">显示取消记号</label>
  </div>
  <div class="keys">
    <button v-for="(key,i) in names" :key="key" :aria-label="pretty(key)+(small?' 小调':' 大调')"
      :aria-pressed="key===current" @click="emit('choose',key)">
      <b>{{pretty(key)}}</b>
      <span>{{ Math.abs(i - 7) }}{{ i === 7 ? '♮' : i < 7 ? '♭' : '♯' }}</span>
    </button>
  </div>
</template>

<style scoped>
.scope { display:flex; gap:4px; margin-bottom:6px }
.scope button { height:28px; padding:0 12px; font-size:13px }
.scope label { display:flex; align-items:center; gap:6px; margin-left:auto; font-size:13px; color:var(--nk-muted); accent-color:var(--nk-accent) }
.keys { display:grid; grid-template-columns:repeat(5,minmax(0,1fr)); gap:5px }
.keys button { height:38px; gap:5px; padding:0; background:var(--nk-surface) }
.keys span { font-size:11px; color:var(--nk-muted) }
.keys b { font-size:16px; font-weight:600 }
@container (max-width:375px) { .keys button { gap:2px } .keys span {font-size:10px} }
</style>
