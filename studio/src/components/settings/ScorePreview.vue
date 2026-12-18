<script setup lang="ts">
import { computed, nextTick, onScopeDispose, ref, watch } from 'vue'
import { NotaPanel, useNotaEditor, type ToolRequest } from '@notakit/vue'
import { useStudio } from '../../composables/workspace'

const props = defineProps<{ signature?: ToolRequest }>()
const { editor, state, previewEditor, cancelPreview, popup, run, notify } = useStudio()
const field = props.signature?.kind as 'time' | 'key' | 'clef' | undefined
// 在临时会话上排版。预览不写原谱的历史、自动恢复和文件保存点。
const draft = useNotaEditor()
const ready = ref(false)
const canRemove = computed(() => field && editor.getSignature(props.signature).changed?.(field))
const apply = ref<HTMLButtonElement>()
let commit: (() => boolean) | undefined
let source = ''
function reset() {
  draft.replaceScore(source)
  draft.setZoom(state.zoom)
  draft.setWidth(state.width)
  if (state.selected >= 0) draft.selectNotes(state.selection.indices, state.selected)
}
watch(() => draft.ready, loaded => {
  if (!loaded) return
  source = editor.getScoreJSON()
  reset()
  ready.value = true
})
function chooseSignature(value: string, cancel: boolean) {
  if (!field) return
  reset()
  if (!draft.setSignature(field, value, props.signature, cancel)) {
    previewEditor.value = undefined
    commit = undefined
    if (draft.state.notice) notify(draft.state.notice)
    return
  }
  cancelPreview.value = close
  previewEditor.value = draft
  commit = () => editor.setSignature(field, value, props.signature, cancel)
  nextTick(() => apply.value?.focus({ preventScroll: true }))
}
const request = computed<ToolRequest>(() => field
  ? { ...props.signature, kind: field, settingsSection: field, chooseSignature }
  : { kind: 'display', settingsSection: 'fonts' })
watch(() => draft.state.print.fonts, fonts => {
  if (!ready.value || field || !draft.canUndo) return
  cancelPreview.value = close
  previewEditor.value = draft
  commit = () => editor.setPrint({ fonts })
}, { flush: 'post' })
function close() {
  if (cancelPreview.value === close) cancelPreview.value = undefined
  if (field) popup.value = undefined
  else reset()
  previewEditor.value = undefined
  commit = undefined
  nextTick(editor.focus)
}
function confirm() {
  const action = commit
  if (action && source === editor.getScoreJSON()) {
    run(action)
    if (!field) source = editor.getScoreJSON()
  }
  close()
}
editor.onDocumentChange(() => {
  if (!field && editor.ready) {
    source = editor.getScoreJSON()
    if (previewEditor.value === draft) previewEditor.value = undefined
    if (cancelPreview.value === close) cancelPreview.value = undefined
    reset()
  } else if (field) popup.value = undefined
})
onScopeDispose(() => {
  if (previewEditor.value === draft) previewEditor.value = undefined
  if (cancelPreview.value === close) cancelPreview.value = undefined
})
</script>

<template>
  <div class="score-preview" @keydown.esc="!$event.isComposing && close()">
    <NotaPanel v-if="ready" :editor="draft" :request="request" hide-modes />
    <div class="pair" v-if="field || previewEditor === draft">
      <button v-if="canRemove" class="remove" @click="chooseSignature('', false)">移除变化</button>
      <small v-if="previewEditor === draft">预览中</small>
      <button @click="close">取消</button>
      <button ref="apply" :disabled="previewEditor !== draft" class="confirm" @click="confirm">应用</button>
    </div>
  </div>
</template>

<style scoped>
.pair { justify-content:flex-end; margin:6px 10px 10px }
.pair small { margin-right:auto }
.pair button { flex:0 0 auto; min-width:58px }
.pair .confirm { background:var(--accent); color:var(--desk) }
.pair .remove { margin-right:auto }
.score-preview :deep(.nk-switch-head) { display:none }
</style>
