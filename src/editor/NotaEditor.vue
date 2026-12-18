<script setup lang="ts">
import type { LayoutOptions } from '../engine/input'
import type { PlaybackPosition } from '../engine/performance'
import ScoreAlert from './view/ScoreAlert.vue'
import {
  useNotaEditor,
  type EditorMode,
  type NotaEditorOptions,
  type PanelMode,
  type PanelLayout,
  type SourceError,
  type LayoutSize,
  type KeyboardTool,
  type ToolRequest,
} from './api'
import { ref, watch } from 'vue'
import { NotaKeyboard, NotaToolbar } from './controls/editorControls'
import NotaView from './NotaView.vue'

const props = defineProps<{
  source?: string
  layoutOptions?: LayoutOptions
  mode?: EditorMode
  selectionDelete?: NotaEditorOptions['selectionDelete']
  panelMode?: PanelMode
  onRequestTool?: (request: ToolRequest) => void
  hideModes?: boolean
  keyboardTools?: readonly KeyboardTool[]
  theme?: string
  playback?: PlaybackPosition | null
  followPlayback?: boolean
}>()
const panelLayout = defineModel<PanelLayout>('panelLayout')
const inputMode = defineModel<'keyboard' | 'compact'>('inputMode', { default: 'keyboard' })
const emit = defineEmits<{
  layout: [size: LayoutSize]
  ready: [ok: boolean]
  'update:mode': [mode: EditorMode]
  'update:source': [source: string]
  'source-error': [error: SourceError]
}>()
const view = ref<InstanceType<typeof NotaView>>()
const editor = useNotaEditor({
  get layoutOptions() { return props.layoutOptions },
  get panelLayout() { return panelLayout.value },
  onPanelLayoutChange: value => { panelLayout.value = value },
  get source() { return props.source },
  get mode() { return props.mode },
  get selectionDelete() { return props.selectionDelete },
  get pitchInput() { return inputMode.value === 'compact' ? 'nearby' as const : 'register' as const },
  get keyboardTools() { return props.keyboardTools },
  onSourceChange: source => emit('update:source', source),
  onModeChange: mode => emit('update:mode', mode),
  onSourceError: error => emit('source-error', error),
})
watch(() => editor.failed, failed => {
  if (failed) emit('ready', false)
})
defineExpose({
  editor,
  setMode: editor.setMode, load: editor.load, getSource: editor.getSource,
  getScore: editor.getScore, getScoreJSON: editor.getScoreJSON, replaceScore: editor.replaceScore,
  draft: editor.draft, restore: editor.restore, focus: editor.focus,
  exportSvg: async () => {
    if (!view.value) throw Error('请等待制谱引擎就绪')
    return view.value.exportSvg()
  },
})
</script>

<template>
  <div v-if="editor.ready" class="nk-editor nk-theme" :style="{ '--nk-brand': theme }">
    <div class="nk-paper">
      <component :is="inputMode === 'keyboard' ? NotaKeyboard : NotaToolbar"
        :editor="editor" :hide-modes="hideModes" :theme="theme" :panel-mode="panelMode" :on-request-tool="onRequestTool" switchable
        @switch="inputMode = inputMode === 'keyboard' ? 'compact' : 'keyboard'" />
      <NotaView ref="view" :editor="editor" :playback="playback" :follow-playback="followPlayback"
        :on-request-tool="onRequestTool" @layout="emit('layout', $event)" @ready="emit('ready', $event)" />
    </div>
  </div>
  <ScoreAlert v-else-if="editor.failed" retryable @retry="editor.retry">乐谱编辑器加载失败</ScoreAlert>
  <div v-else role="status">正在加载制谱引擎…</div>
</template>
