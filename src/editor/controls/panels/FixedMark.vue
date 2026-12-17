<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { dynamics, type NotaEditorInstance } from '../../api'
import MarkValue from './MarkValue.vue'
import { clefNames } from '../../marks/catalog'

const props = defineProps<{ editor: NotaEditorInstance; bar: number; voice: number; absent: boolean }>()
const emit = defineEmits<{ done: [] }>()
const meter = computed(() => props.editor.getMeter(props.bar))
const beat = ref('0')
const custom = ref('')
const mark = ref('text')
const text = ref('')
const clef = ref('treble')
const bpm = ref(120)
const error = ref('')
watch(() => props.bar, () => { beat.value = '0' })
const value = computed(() => mark.value === 'tempo' ? String(bpm.value) : mark.value === 'toClef' ? clef.value : text.value)
watch(mark, () => { text.value = ''; error.value = '' })
function add() {
  try {
    if (props.editor.addFixedMark(props.bar, props.voice, beat.value === 'custom' ? custom.value.trim() : beat.value, mark.value, value.value)) emit('done')
  } catch (e) { error.value = (e as Error).message }
}
</script>
<template>
  <label>拍位<select v-model="beat" aria-label="拍位">
    <option value="0">{{ meter ? '第 1 拍' : '小节起点' }}</option>
    <template v-if="meter">
      <option v-for="n in meter.beats - 1" :key="n" :value="n + '/' + meter.unit">第 {{ n+1 }} 拍</option>
    </template>
    <option value="custom">自定义偏移</option>
  </select></label>
  <label v-if="beat === 'custom'">距小节起点<input v-model="custom" placeholder="如 1/8" /></label>
  <label>记号<select aria-label="固定记号类型" v-model="mark">
    <option value="text">上方文字</option><option value="below">下方文字</option>
    <option value="chord">和弦名称</option><option value="roman">罗马数字</option><option value="function">和声功能</option>
    <option value="tempo">速度</option><option value="toClef">谱号</option>
    <optgroup label="力度"><option v-for="d in dynamics" :key="d">{{ d }}</option></optgroup>
  </select></label>
  <select v-if="mark === 'toClef'" v-model="clef" aria-label="固定谱号">
    <option v-for="(label, id) in clefNames" :key="id" :value="id">{{ label }}</option>
  </select>
  <label v-else-if="mark === 'tempo'">每分钟拍数<input type="number" v-model.number="bpm" min="1" max="65535" /></label>
  <MarkValue v-else-if="!dynamics.some(d => d === mark)" :kind="mark" v-model="text" label="固定记号内容" />
  <button class="apply" :disabled="absent" @click="add">添加固定记号</button>
  <small v-if="absent">请选有声部参与的小节</small>
  <span v-if="error" role="alert">{{ error }}</span>
</template>
