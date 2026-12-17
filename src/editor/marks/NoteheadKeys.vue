<script setup lang="ts">
import { useNotaPanels, type Pitch, type NotaEditorInstance, type Notehead } from '../api'
import { computed } from 'vue'
import ToolControl from '../controls/ToolControl.vue'

const props = defineProps<{ editor: NotaEditorInstance; pitch?: Pitch }>()
const { remember } = useNotaPanels(props.editor).tools
const heads: [Notehead, string, string][] = [
  ['normal', '普通', '\uE0A4'],
  ['x', '叉形', '\uE0A9'],
  ['plus', '十字', '\uE0AF'],
  ['circleX', '圈叉', '\uE0B3'],
  ['diamond', '菱形', '\uE0DB'],
  ['triangle', '倒三角', '\uE0C7'],
  ['square', '方形', '\uE0B9'],
  ['slash', '斜框', '\uE103'],
  ['slashDiamond', '菱形斜线', '\uE104'],
]
const targets = computed(() => {
  if (props.editor.state.selection.count > 1) return props.editor.state.selectedPitches
  return props.pitch ? [props.pitch] : []
})
function change(head: Notehead) {
  if (props.editor.setNotehead(head, props.pitch?.id)) remember('notes')
}
</script>

<template>
  <div class="heads" role="group" aria-label="符头">
    <span>符头</span>
    <ToolControl v-for="[head, label, glyph] in heads" :key="head" :label="label + '符头'"
      :disabled="!targets.length" :aria-pressed="!!targets.length && targets.every(p => p.head === head)"
      @click="change(head)">
      <svg class="glyph" viewBox="0 0 30 36" aria-hidden="true">
        <text x="15" y="18" font-size="29" text-anchor="middle">{{ glyph }}</text>
      </svg>
    </ToolControl>
  </div>
</template>

<style scoped>
.heads > span { white-space: nowrap }
.heads :deep(button) { flex: 1; max-width: 46px; padding: 0 }
.heads :deep(svg) { max-width: 100% }
</style>
