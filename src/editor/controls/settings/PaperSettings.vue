<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { PageOptions, Paper } from '../../../engine/input'
import type { NotaEditorInstance } from '../../api'

const { editor } = defineProps<{ editor: NotaEditorInstance }>()
const presets = { A3: [297, 420], A4: [210, 297], A5: [148, 210], B5: [176, 250], Letter: [215.9, 279.4] } as const
const sides = ['上', '右', '下', '左']
const print = computed(() => editor.state.print)
const preset = ref<keyof typeof presets | 'custom'>('A4')
const landscape = ref(false)
const lengths = ref<string[]>([])
const margins = ref<string[]>([])
const error = ref('')
const mm = (s: string) => s.slice(0, -2)

function reset() {
  const paper = print.value.paper ?? 'A4'
  preset.value = typeof paper === 'string' ? paper : 'custom'
  lengths.value = typeof paper === 'string' ? presets[paper].map(String) : paper.Custom.map(mm)
  landscape.value = !!print.value.landscape
  margins.value = print.value.margins?.map(mm) ?? sides.map(() => '15')
  error.value = ''
}
watch(print, reset, { immediate: true })
function apply() {
  const valid = (n: string) => /^\d+(\.\d+)?$/.test(n) && Number(n) <= 2000
  const [short, long] = lengths.value.map(Number)
  if (!lengths.value.every(valid) || short <= 0 || long < short) {
    error.value = '短边和长边应大于 0 且不超过 2000 毫米，短边不能大于长边'
    return
  }
  if (!margins.value.every(valid)) {
    error.value = '页边距应为 0 至 2000 毫米'
    return
  }
  const [top, right, bottom, left] = margins.value.map(Number)
  const [width, height] = landscape.value ? [long, short] : [short, long]
  if (width - left - right <= 10 * 25.4 / 72 || height <= top + bottom) {
    error.value = '页边距过大或纸张太小，无法容纳谱面'
    return
  }
  const paper: Paper = preset.value === 'custom'
    ? { Custom: [lengths.value[0] + 'mm', lengths.value[1] + 'mm'] }
    : preset.value
  const next: PageOptions = {
    paper,
    landscape: landscape.value,
    margins: margins.value.every(n => Number(n) === 15)
      ? undefined
      : [top + 'mm', right + 'mm', bottom + 'mm', left + 'mm'],
  }
  error.value = ''
  editor.setPrint(next)
}
function restore() {
  editor.setPrint({ paper: 'A4', landscape: false, margins: undefined })
  reset()
}
function choose() {
  if (preset.value !== 'custom') lengths.value = presets[preset.value].map(String)
  apply()
}
function orient(horizontal: boolean) {
  landscape.value = horizontal
  apply()
}
</script>

<template>
  <section class="paper-settings" aria-label="页面设置">
    <div>
      <label>纸张
        <select v-model="preset" aria-label="纸张尺寸" @change="choose">
          <option v-for="([w, h], key) in presets" :key="key" :value="key">
            {{ key }} · {{ landscape ? h : w }} × {{ landscape ? w : h }} mm
          </option>
          <option value="custom">自定义</option>
        </select>
      </label>
      <div>
        <button :aria-pressed="!landscape" @click="orient(false)">纵向</button>
        <button :aria-pressed="landscape" @click="orient(true)">横向</button>
      </div>
    </div>
    <div v-if="preset === 'custom'">
      <label v-for="(edge, i) in ['短边', '长边']" :key="edge">
        {{ edge }}
        <input v-model.trim="lengths[i]" inputmode="decimal" :aria-label="edge + '（毫米）'"
          @change="apply" @keydown.enter.prevent="apply" />mm
      </label>
    </div>
    <div>
      <span>页边距 (mm)</span>
      <div class="margins">
        <label v-for="(side, i) in sides" :key="side">
          {{ side }}
          <input v-model.trim="margins[i]" inputmode="decimal" :aria-label="side + '页边距（毫米）'"
            @change="apply" @keydown.enter.prevent="apply" />
        </label>
      </div>
      <button @click="restore">恢复默认</button>
    </div>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
</template>

<style scoped>
.paper-settings { display: grid; gap: 10px; color: var(--nk-muted); padding: 10px 0; border-block: 1px solid var(--nk-line); }
div, label { display: flex; align-items: center; gap: 6px; }
div { flex-wrap: wrap; }
section > div { gap: 8px 16px; }
input, select {
  height: 34px; padding: 0 7px; border: 1px solid var(--nk-line); border-radius: 6px;
  font: inherit; background: var(--nk-surface); color: var(--nk-text); box-sizing: border-box;
}
input { width: 68px; }
.margins input { width: 60px; }
button:not([aria-pressed=true]) { background: var(--nk-surface); color: var(--nk-text); }
p { margin: 0; color: var(--nk-danger); font-size: 13px; }
@container (max-width: 410px) {
  .margins { display: grid; grid-template-columns: repeat(2, 1fr); gap: 8px 16px; }
}
</style>
