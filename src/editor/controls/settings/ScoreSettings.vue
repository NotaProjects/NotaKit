<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useNotaPanels, type Signature, type ToolPage, type NotaEditorInstance } from '../../api'
import { clefNames } from '../../marks/catalog'
import HeaderSettings from './HeaderSettings.vue'
import FontSettings from './FontSettings.vue'
import PageSettings from './PageSettings.vue'
import PaperSettings from './PaperSettings.vue'
import KeyChoices from './KeyChoices.vue'
import MeterChoices from './MeterChoices.vue'
import { Minus, Plus, Trash2 } from '@lucide/vue'

const props = defineProps<{ editor: NotaEditorInstance; page: ToolPage; fixed?: boolean }>()
const { remember } = useNotaPanels(props.editor).tools
const emit = defineEmits<{ close: [] }>()
const paper = computed(() => props.editor.layoutOptions?.pagination !== 'continuous' && props.editor.state.print.paper)
const width = computed({ get: () => props.editor.state.width, set: value => props.editor.setWidth(value) })
const zoom = computed({ get: () => props.editor.state.zoom, set: value => props.editor.setZoom(value) })
const tab = ref(props.fixed && props.page.settingsSection || props.page.kind as Signature | 'display' | 'header' | 'fonts')
watch(() => props.editor.state.symbols, symbols => { if (symbols) tab.value = 'display' })
const local = computed(() => props.page.at !== undefined || props.page.bar !== undefined)
const data = computed(() => props.editor.getSignature(props.page))
const cancel = ref(false)
watch(data, v => (cancel.value = !!v.cancel), { immediate: true })
const tabs = { key: '调号', time: '拍号', clef: '谱号', display: '显示', header: '谱头', fonts: '字体' }
const glyphs = { treble: '\uE050', bass: '\uE062', alto: '\uE05C', tenor: '\uE05C', percussion: '\uE069' }
const showHeader = computed(() => props.editor.layoutOptions?.showHeader !== false)
watch(showHeader, visible => {
  if (!visible && tab.value === 'header') tab.value = 'display'
}, { immediate: true })
function showTab(id: keyof typeof tabs) {
  if (id === 'header' && !showHeader.value) return false
  if (props.fixed) return id === tab.value
  if (props.editor.state.symbols) return id === 'display'
  return !local.value || (id !== 'display' && id !== 'header' && id !== 'fonts')
}
function apply(value: string) {
  if (tab.value === 'display' || tab.value === 'header' || tab.value === 'fonts') return
  if (props.page.chooseSignature) return props.page.chooseSignature(value, cancel.value)
  const changed = props.editor.setSignature(tab.value, value, props.page, cancel.value)
  if (changed && local.value) remember('bars')
  emit('close')
}
</script>

<template>
  <div v-if="!fixed || !page.settingsSection || local" class="nk-switch-head">
    <template v-for="(label, id) in tabs" :key="id">
      <button v-if="showTab(id)" :aria-pressed="tab === id" @click="tab = id">{{ label }}</button>
    </template>
    <small v-if="local">第 {{ (data.bar ?? 0) + 1 }} 小节</small>
    <button v-if="tab !== 'display' && tab !== 'header' && tab !== 'fonts' && data.changed?.(tab)" :aria-label="'移除' + tabs[tab] + '变化'" @click="apply('')">
      <Trash2 />
    </button>
  </div>
  <KeyChoices
    v-if="tab === 'key'"
    :current="data.header.key ?? 'C'"
    :local="local"
    v-model:cancel="cancel"
    @choose="apply"
  />
  <MeterChoices v-else-if="tab === 'time'" :current="data.header.time" :preview="!!page.chooseSignature" :local="local" @choose="apply" />
  <div v-else-if="tab === 'clef'" class="clefs">
    <button v-for="(label, c) in clefNames" :key="c" :aria-pressed="(data.header.clef ?? 'treble') === c" @click="apply(c)">
      <svg viewBox="0 0 50 48" aria-hidden="true">
        <path v-for="y in [12, 18, 24, 30, 36]" :key="y" :d="'M2 ' + y + 'h46'" stroke="currentColor" opacity=".35" />
        <text
          x="25"
          :y="c === 'treble' ? 30 : c === 'bass' || c === 'tenor' ? 18 : 24"
          text-anchor="middle"
          font-family="Bravura"
          font-size="24"
        >
          {{ glyphs[c] }}
        </text>
      </svg>
      {{ label }}
    </button>
  </div>
  <FontSettings v-else-if="tab === 'fonts'" :editor="editor" />
  <HeaderSettings v-else-if="tab === 'header'" :editor="editor" />
  <div v-else class="display">
    <slot />
    <div class="view-options">
      <div v-if="!editor.state.symbols && editor.layoutOptions?.pagination !== 'continuous'">
        排版
        <button :aria-pressed="!editor.state.print.paper" @click="editor.setPrint({ paper: undefined })">连续</button>
        <button :aria-pressed="!!paper" @click="!paper && editor.setPrint({ paper: 'A4' })">分页</button>
      </div>
      <div v-if="!editor.state.symbols && !paper && editor.layoutOptions?.columnWidthMm == null">
        排版宽度
        <button v-for="(label, w) in { 480: '整栏', 225: '窄栏' }" :key="w" :aria-pressed="width === +w" @click="width = +w">
          {{ label }}
        </button>
      </div>
      <div>
        谱面缩放
        <button aria-label="缩小" :disabled="zoom <= 50" @click="zoom -= 25"><Minus /></button>
        <button aria-label="恢复原始大小" @click="zoom = 100">{{ zoom }}%</button>
        <button aria-label="放大" :disabled="zoom >= 200" @click="zoom += 25"><Plus /></button>
      </div>
    </div>
    <PaperSettings v-if="paper && !editor.state.symbols" :editor="editor" />
    <PageSettings v-if="!editor.state.symbols" :editor="editor" />
  </div>
</template>

<style scoped>
.clefs {
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 5px;
  margin-top: 16px;
}
.clefs button {
  padding: 10px 0;
  flex-direction: column;
  height: auto;
  background: var(--nk-surface);
  font-size: 13px;
}
.clefs button svg {
  width: 100%;
  height: 48px;
  fill: currentColor;
}
.display {
  display: grid;
  gap: 8px;
  margin: 8px 0 0;
}
.view-options {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 24px;
}
.view-options > div {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--nk-muted);
}
.view-options button {
  min-width: 48px;
}
.view-options button:not([aria-pressed='true']) {
  background: var(--nk-surface);
  color: var(--nk-text);
}
.view-options button:first-of-type {
  margin-left: 10px;
}
@container (max-width:390px) {
  .clefs button {
    font-size: 11px;
  }
}
</style>
