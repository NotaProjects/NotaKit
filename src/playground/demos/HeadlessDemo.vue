<script setup lang="ts">
import { nextTick, ref } from 'vue'
import { NotaKeyboard, NotaToolbar, NotaView, NotaPanel, NotaDynamicPanel, useNotaEditor, type ToolRequest } from '@notakit/vue'

const source = defineModel<string>('source', { required: true })
defineProps<{ toolbar: boolean; keyboard: boolean }>()
const editor = useNotaEditor()
const { state } = editor
const lengths = { half: '二分', quarter: '四分', eighth: '八分', '16th': '十六分' }
const dynamics = ['p', 'mf', 'f'] as const
const panel = ref<ToolRequest>()
const container = ref<HTMLElement>()
function open(request: ToolRequest) {
  panel.value = request
  nextTick(() => container.value?.scrollIntoView({ block: 'nearest' }))
}
function close() {
  panel.value = undefined
  editor.focus()
}
</script>

<template>
  <section class="studio">
    <NotaToolbar v-if="toolbar" :editor="editor" hide-modes @request-tool="open" />
    <div class="strip" role="group" aria-label="自定义工具栏">
      <strong>自定义工具栏</strong>
      <button :aria-pressed="state.entering" @click="editor.setEntering(!state.entering)">连续录入</button>
      <button :disabled="!editor.canToggleChord" :aria-pressed="state.chording"
        @click="editor.setChordMode(!state.chording)">和弦</button>
      <button :disabled="!editor.canRemove" @click="editor.remove()">删除</button>
      <span class="space" />
      <button :disabled="!editor.canUndo" @click="editor.undo()">撤销</button>
      <button :disabled="!editor.canRedo" @click="editor.redo()">重做</button>
    </div>
    <NotaView class="sheet" v-model:source="source" :editor="editor" @request-tool="open" />
    <div class="inputs" @click="editor.focus()">
      <div class="strip">
        <strong>时值</strong>
        <button v-for="(label, value) in lengths" :key="value" :aria-pressed="state.duration === value"
          @click="editor.setDuration(value)">{{ label }}</button>
        <button :disabled="!editor.canSetDotted" :aria-pressed="state.dotted"
          @click="editor.setDotted(!state.dotted)">附点</button>
      </div>
      <div class="strip">
        <strong>力度</strong>
        <button v-for="value in dynamics" :key="value" class="dynamic" :disabled="!editor.canSetDynamic"
          :aria-pressed="state.note?.dynamic === value" @click="editor.setDynamic(value)">{{ value }}</button>
        <button @click="open({ kind: 'dynamic' })">全部力度</button>
      </div>
      <div class="keys" role="group" aria-label="自定义键盘">
        <button v-for="key in state.pitchKeys" :key="key.label" :disabled="!editor.canWritePitch"
          @click="editor.writePitch(key.pitch)">{{ key.label }}</button>
        <button @click="editor.writeRest()">休止</button>
      </div>
    </div>
    <div v-if="panel" ref="container" class="panel">
      <div class="strip"><strong>官方面板</strong><span class="space" /><button @click="close">收起面板</button></div>
      <NotaDynamicPanel v-if="panel.kind === 'dynamic'" :editor="editor" @close="close" />
      <NotaPanel v-else :editor="editor" :request="panel" hide-modes @close="close" />
    </div>
    <NotaKeyboard v-if="keyboard" :editor="editor" hide-modes @request-tool="open" />
    <details open>
      <summary>NotaScript · {{ state.selection.count ? '已选 ' + state.selection.count + ' 个音符' : '未选音符' }}</summary>
      <pre>{{ source }}</pre>
    </details>
  </section>
</template>

<style scoped>
.studio { color:#203044; background:white; border:1px solid #dce4ee; border-radius:12px; overflow:clip; margin-bottom:20px; font:14px/1.5 system-ui }
.studio .sheet { min-height:134px; padding-block:22px; box-sizing:border-box }
.strip, .inputs { display:flex; align-items:center; flex-wrap:wrap; gap:6px }
.strip { padding:12px 16px; border-bottom:1px solid #e4eaf1 }
.strip strong { margin-right:8px; font-weight:600 }
.space { flex:1 }
button { border:1px solid #dce4ee; border-radius:7px; background:white; padding:7px 12px; color:inherit; cursor:pointer; font:inherit }
button:disabled { opacity:.45; cursor:default }
button:enabled:hover { border-color:#2463dc }
button:active:enabled, button[aria-pressed=true] { background:#2463dc; color:white; border-color:#2463dc }
.inputs { justify-content:space-between; padding:16px; gap:14px; background:#f4f7fb }
.inputs .strip { padding:0; border:0 }
.dynamic { font:bold italic 19px/21px Georgia, serif; min-width:48px }
.keys { width:100%; display:grid; grid-template-columns:repeat(8,1fr); gap:6px }
.keys button { font-weight:600; padding:14px 0; box-shadow:0 2px #e1e7f0 }
.panel { border-block:1px solid #e4eaf1 }
details { padding:14px 16px; color:#506077 }
summary { cursor:pointer }
pre { margin:10px 0 0; white-space:pre-wrap; overflow-wrap:anywhere; font-size:13px; line-height:1.7 }
@media (max-width:620px) {
  .strip, .inputs { padding:10px; gap:5px }
  .studio > .strip strong { width:100% }
  button { padding:7px; font-size:13px }
  .inputs { gap:12px }
  .keys { grid-template-columns:repeat(4,1fr) }
}
@media print { .strip, .inputs, .panel, details { display:none } .studio { border:0 } }
</style>
