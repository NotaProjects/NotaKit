<script setup lang="ts">
import { useNotaPanels, type NotaEditorInstance } from '../../api'
import { computed, ref, watch } from 'vue'
import { RotateCcw } from '@lucide/vue'
import { rangeInfo } from '../../marks/selection'
import ToolControl from '../ToolControl.vue'
import TupletIcon from '../glyphs/TupletIcon.vue'

const props = defineProps<{ editor: NotaEditorInstance }>()
const { remember } = useNotaPanels(props.editor).tools
const emit = defineEmits<{ close: [] }>()
const presets = [
  [2, 3],
  [3, 2],
  [4, 3],
  [5, 4],
  [6, 4],
  [7, 4],
  [8, 4],
  [9, 8],
]
const labels = ['二', '三', '四', '五', '六', '七', '八', '九']
const selection = computed(() => props.editor.state.selection)
const groups = computed(() => props.editor.getTuplets())
const existing = computed(() => groups.value.existing)
const adjacent = computed(() => groups.value.adjacent)
const active = computed(() => existing.value ?? adjacent.value)
const remaining = computed(() => {
  const value = active.value?.remaining
  if (value?.num) return value.den === 1 ? String(value.num) : value.num + '/' + value.den
})
const initial = presets.find(([n]) => n === selection.value.count) ?? [3, 2]
const count = ref(initial[0])
const normal = ref(initial[1])
const error = ref('')
const bracket = ref<boolean | null>(null)
watch(
  active,
  g => {
    bracket.value = g?.bracket ?? null
    if (g) preset(g.count, g.normal)
  },
  { immediate: true }
)
const range = computed(() => rangeInfo(props.editor, 'tuplet*'))
const valid = computed(() => [count.value, normal.value].every(n => Number.isInteger(n) && n > 0 && n < 1000))
function preset(n: number, m: number) {
  count.value = n
  normal.value = m
  error.value = ''
}
function resume() {
  const group = active.value
  if (!group) return
  props.editor.select(group.last)
  props.editor.setEntering(true)
  emit('close')
}
function apply(action: 'apply' | 'remove' | 'extend' = 'apply') {
  try {
    if (props.editor.setTuplet(count.value, normal.value, action, bracket.value)) remember('tuplet')
    emit('close')
  } catch (e) {
    error.value = (e as Error).message
  }
}
</script>

<template>
  <div class="nk-switch-head">
    <strong>连音组</strong>
    <small role="status" v-if="remaining">还差 {{ remaining }} 全音符时值</small>
    <small role="status" v-else>{{
      existing && selection.count === 1 ? '已选整组' : range.ready ? '已选 ' + selection.count + ' 音' : range.hint
    }}</small>
    <button v-if="adjacent" type="button" class="complete" @click="apply('extend')">补入连音组</button>
    <button v-else-if="remaining" type="button" class="complete" @click="resume">继续录入</button>
    <ToolControl v-if="editor.state.note" label="重新选取" @click="editor.select(-1)"><RotateCcw /></ToolControl>
  </div>
  <div class="ratios">
    <ToolControl
      v-for="([n, m], i) in presets"
      :key="n"
      :label="labels[i] + '连音'"
      :hint="n + ' 个音占 ' + m + ' 个音的时值'"
      :aria-pressed="count === n && normal === m"
      @click="preset(n, m)"
    >
      <TupletIcon :count="n" />
    </ToolControl>
  </div>
  <form @submit.prevent="apply()">
    <input v-model.number="count" inputmode="numeric" aria-label="连音个数" maxlength="3" />
    <span>占</span>
    <input v-model.number="normal" inputmode="numeric" aria-label="占用个数" maxlength="3" />
    <select aria-label="连音括号" v-model="bracket">
      <option :value="null">自动括号</option>
      <option :value="true">显示括号</option>
      <option :value="false">只显示数字</option>
    </select>
    <button v-if="existing" type="button" aria-label="移除连音组" @click="apply('remove')">移除</button>
    <button class="apply" :disabled="!valid || (!range.ready && !(existing && selection.count === 1))">应用</button>
  </form>
  <p v-if="error" role="alert">{{ error }}</p>
</template>

<style scoped>
.complete {
  color: var(--nk-accent);
  background: var(--nk-accent-soft);
  white-space: nowrap;
}
.ratios {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 5px;
}
.ratios :deep(button) {
  background: var(--nk-surface);
  height: 44px;
  padding: 0;
}
.ratios :deep(.nk-tuplet-icon) {
  width: 42px;
  height: 32px;
}
form select { height:34px; font:inherit; font-size:13px; border:1px solid var(--nk-line); border-radius:6px; color:var(--nk-text); background:var(--nk-surface) }
form {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 10px;
  color: var(--nk-muted);
}
input {
  width: 50px;
  height: 34px;
  border: 1px solid var(--nk-line);
  border-radius: 6px;
  background: var(--nk-surface);
  color: var(--nk-text);
  font: inherit;
  text-align: center;
}
.apply {
  margin-left: auto;
  padding: 0 16px;
  background: var(--nk-accent);
  color: var(--nk-on-accent);
}
p {
  margin: 5px 0;
  color: var(--nk-danger);
}
</style>
