<script setup lang="ts">
import { useNotaPanels, type NotaEditorInstance } from '../../api'
import { computed, ref } from 'vue'
import ToolControl from '../ToolControl.vue'

const props = defineProps<{ editor: NotaEditorInstance; bar?: number }>()
const { remember } = useNotaPanels(props.editor).tools
const emit = defineEmits<{ done: [] }>()
const count = ref(1)
const current = computed(() => props.editor.getMeasure(props.bar))
const after = computed(() => props.bar ?? props.editor.state.lastSelectedBar)
const valid = computed(() => Number.isInteger(count.value) && count.value > 0 && count.value <= 256)
function done() {
  remember('blanks')
  emit('done')
}
function insert() {
  if (!valid.value) return
  if (props.editor.insertBlankMeasures(count.value, props.bar)) done()
}
function clear() {
  if (current.value?.count && props.editor.clearMeasure(props.bar)) done()
}
</script>

<template>
  <div class="blank-measures">
    <div class="counter">
      <button aria-label="减少空小节" :disabled="count <= 1" @click="count--">−</button>
      <input v-model.number="count" type="number" inputmode="numeric" min="1" max="256"
      aria-label="空小节数量" @keydown.enter.stop.prevent="insert" />
      <button aria-label="增加空小节" :disabled="count >= 256" @click="count++">+</button>
    </div>
    <ToolControl class="add" label="添加空小节" :disabled="!valid" @click="insert"
      :hint="after === undefined ? '在谱尾追加作答空' : '在第 ' + (after + 1) + ' 小节后插入作答空'">
      添加空小节
    </ToolControl>
    <ToolControl label="清空本小节" :disabled="!current?.count" @click="clear"
      :hint="current ? '清空本小节各声部的内容，保留小节线' : '先选择一个小节或其中的音符'">
      清空本小节
    </ToolControl>
    <span v-if="!valid" role="alert">每次可添加 1 至 256 个空小节</span>
  </div>
</template>

<style scoped>
.blank-measures {
  display:flex; align-items:center; justify-content:center; flex-wrap:wrap;
  gap:6px; margin:4px 0 8px;
}
.nk-mark-scroll .blank-measures { justify-content:flex-start; margin-top:0 }
.counter { display:flex; align-items:center; background:var(--nk-surface); border-radius:6px }
.counter button { width:32px; padding:0; font-size:17px }
.counter input { appearance:textfield; text-align:center }
.counter input::-webkit-inner-spin-button { appearance:none }
.blank-measures .counter input[type="number"] {
  width:46px; height:34px; padding:0 5px; font:inherit; text-align:center;
  background:var(--nk-surface); color:var(--nk-text); border:1px solid var(--nk-line); border-radius:6px;
}
.blank-measures button { background:var(--nk-surface) }
.blank-measures .add { color:var(--nk-accent); background:var(--nk-accent-soft) }
.blank-measures [role="alert"] { color:var(--nk-danger) }
@container (max-width:360px) {
  .blank-measures { font-size:13px }
  .blank-measures button { padding:0 6px }
  .blank-measures .counter input[type="number"] { width:40px }
}
</style>
