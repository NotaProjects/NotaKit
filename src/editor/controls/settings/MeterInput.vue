<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { isTime } from '../../api'

const props = defineProps<{ value: string; preview?: boolean }>()
defineEmits<{ choose: [value: string] }>()
const [top, bottom = '4'] = props.value.split('/')
const beats = ref(top)
const unit = ref(bottom)
const numerator = ref<HTMLInputElement>()
const denominator = ref<HTMLSelectElement>()
const meter = computed(() => beats.value + '/' + unit.value)

// 既可以分格输入，也可以在上格直接粘贴完整拍号。
watch(beats, value => {
  if (!value.includes('/')) return
  const [a, ...rest] = value.split('/')
  beats.value = a
  unit.value = rest.join('/')
  denominator.value?.focus()
})
</script>

<template>
  <form aria-label="自定义拍号" @submit.prevent="isTime(meter) && $emit('choose', meter)">
    <div class="fraction">
      <input ref="numerator" v-model.trim="beats" aria-label="拍号分子" autocomplete="off" placeholder=" " enterkeyhint="next"
        :style="{ width: Math.max(4, beats.length + 1) + 'ch' }" @focus="numerator?.select()"
        @keydown.enter.prevent="denominator?.focus()" @keydown.down.prevent="denominator?.focus()">
      <span aria-hidden="true"></span>
      <select ref="denominator" v-model="unit" aria-label="拍号分母">
        <option v-for="n in [1,2,4,8,16,32,64,128]" :key="n" :value="String(n)">{{ n }}</option>
      </select>
    </div>
    <button type="submit" :disabled="!isTime(meter)">{{ preview ? '预览' : '确定' }}</button>
  </form>
</template>

<style scoped>
form { display:flex; align-items:center; justify-content:center; gap:16px; min-width:0; background:var(--nk-surface); border-radius:7px }
.fraction { display:grid; justify-items:center; gap:5px; max-width:55%; min-width:0; grid-template-columns:minmax(0,1fr) }
select { width:7ch }
input { width:4ch }
input, select { max-width:100%; min-width:0; height:38px; border:1.5px solid var(--nk-muted); border-radius:4px; padding:0 2px;
  background:var(--nk-surface); color:inherit; font:600 16px system-ui; text-align:center }
input:focus, select:focus { outline:none; border-color:var(--nk-accent); box-shadow:0 0 0 2px var(--nk-accent-soft); background:var(--nk-accent-soft) }
input:placeholder-shown:focus, input::selection { background:var(--nk-accent); color:var(--nk-on-accent) }
span { width:100%; height:2px; background:var(--nk-text) }
button { flex:none; padding:0 12px; color:var(--nk-muted) }
button:enabled { background:var(--nk-accent); color:var(--nk-on-accent) }
@container (max-width:450px) {
  form { gap:6px }
  button { font-size:13px; padding:0 6px }
}
</style>
