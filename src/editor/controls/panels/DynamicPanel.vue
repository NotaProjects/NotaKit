<script setup lang="ts">
import { useNotaPanels, dynamics, type NotaEditorInstance } from '../../api'
import DynamicGlyph from '../glyphs/DynamicGlyph.vue'
import ToolControl from '../ToolControl.vue'
import { dynamicMeanings } from '../../marks/meanings'
const props=defineProps<{editor:NotaEditorInstance}>()
const { remember } = useNotaPanels(props.editor).tools
const emit=defineEmits<{close:[]}>()
function choose(dynamic?: typeof dynamics[number]){
  const changed = props.editor.setDynamic(dynamic)
  if (changed) remember('dynamic')
  emit('close')
}
</script>

<template>
  <div class="nk-dynamics">
    <ToolControl v-for="d in dynamics" :key="d" :label="d" :hint="dynamicMeanings[d]" :aria-pressed="editor.state.note?.dynamic===d"
      :disabled="!editor.canSetDynamic" @click="choose(d)" @contextmenu="editor.onSymbolContextMenu?.(d, $event)">
      <DynamicGlyph :value="d" />
    </ToolControl>
  </div>
  <div v-if="!editor.state.symbols" class="nk-dynamic-foot">
    <span v-if="!editor.state.note">点选谱面上的音符后设置力度</span>
    <button v-else-if="editor.state.note.dynamic" @click="choose()">清除力度</button>
  </div>
</template>
<style>
.nk-dynamics { display:grid; grid-template-columns:repeat(8,minmax(0,1fr)); gap:5px }
.nk-dynamics button { padding:0; height:56px; background:var(--nk-surface) }
.nk-dynamic-foot { font-size:13px; color:var(--nk-muted); text-align:right }
.nk-dynamic-foot span { line-height:32px }
@container (max-width:500px) {
  .nk-dynamics { grid-template-columns:repeat(4,1fr); gap:3px }
  .nk-dynamics button { height:36px }
}
</style>
