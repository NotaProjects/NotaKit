<script setup lang="ts">
import { useNotaPanels, unitOf, allDurations, type NotaEditorInstance } from '../../api'
import { computed, ref, watch } from 'vue'
import { Minus, Plus } from '@lucide/vue'
import DurationGlyph from '../glyphs/DurationGlyph.vue'
import ToolControl from '../ToolControl.vue'

const props = defineProps<{ editor: NotaEditorInstance; mark?: number }>()
const { remember } = useNotaPanels(props.editor).tools
const emit = defineEmits<{ close: [] }>()
const beats = [...allDurations].reverse()
const target = computed(() => props.editor.state.note)
const existing = computed(() => props.editor.getTempo(props.mark))
const unit = ref(4)
const dots = ref(0)
const bpm = ref(120)
const valid = computed(() => Number.isInteger(bpm.value) && bpm.value >= 1 && bpm.value <= 65535)
const error = ref('')
watch(existing, mark => {
  error.value = ''
  if (!mark) return
  bpm.value = mark.bpm
  unit.value = mark.unit
  dots.value = mark.dots
}, { immediate: true })

function save(deleting = false) {
  const mark = existing.value
  if (deleting ? !mark : !valid.value || !(mark || target.value)) return
  try {
    if (props.editor.setTempo(deleting ? null : bpm.value, unit.value, dots.value, props.mark)) remember('tempo')
    emit('close')
  } catch (e) {
    error.value = (e as Error).message
  }
}
</script>

<template>
  <form class="tempo" aria-label="节拍器速度" @submit.prevent="save()">
    <div class="beats" role="group" aria-label="拍值">
      <ToolControl v-for="beat in beats" :key="beat" :label="'拍值 1/' + unitOf(beat)"
        :aria-pressed="unit === unitOf(beat)" @click="unit = unitOf(beat)">
        <DurationGlyph :value="beat" />
      </ToolControl>
      <ToolControl label="附点" :aria-pressed="dots > 0" @click="dots = dots ? 0 : 1">
        <svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="2.5" fill="currentColor" /></svg>
      </ToolControl>
    </div>
    <div class="rate">
      <span>每分钟拍数</span>
      <div class="counter">
        <ToolControl label="减速" :disabled="bpm <= 1" @click="bpm--"><Minus /></ToolControl>
        <input type="number" aria-label="每分钟拍数" v-model.number="bpm" inputmode="numeric" required min="1" max="65535" />
        <ToolControl label="加速" :disabled="bpm >= 65535" @click="bpm++"><Plus /></ToolControl>
      </div>
    </div>
    <div class="actions">
      <button v-if="existing" type="button" @click="save(true)">删除记号</button>
      <span v-else-if="!target">请在谱面上选择起始音</span>
      <button class="save" :disabled="!valid || !(target || existing)" aria-label="应用记号">确定</button>
    </div>
    <span role="alert" v-if="error">{{ error }}</span>
  </form>
</template>

<style scoped>
.tempo { display:grid; gap:10px; color:var(--nk-muted); font-size:13px }
.beats { display:grid; grid-template-columns:repeat(9,minmax(0,1fr)); gap:4px }
.beats :deep(button), .counter { background:var(--nk-surface); border-radius:6px }
.beats :deep(button), .counter :deep(button) { min-width:0; padding:0; height:40px }
.beats :deep(svg) { max-width:100% }
.rate, .counter, .actions { display:flex; align-items:center; gap:8px }
.counter { gap:0 }
.counter :deep(button) { width:38px }
.counter input {
  width:76px; height:36px; color:var(--nk-text); border:0; background:transparent;
  font:600 18px system-ui; text-align:center; appearance:textfield; border-radius:4px
}
.counter input::-webkit-inner-spin-button { appearance:none }
.save { margin-left:auto; color:var(--nk-on-accent); background:var(--nk-accent); padding:0 18px }
.save:disabled { opacity:.4 }
</style>
