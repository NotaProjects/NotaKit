<script setup lang="ts">
import { computed } from 'vue'
import QuickMarks from './QuickMarks.vue'
import { type ToolbarPage, type NotaEditorInstance } from '../../api'
import ToolControl from '../ToolControl.vue'

const props = defineProps<{ editor: NotaEditorInstance; expanded?: boolean }>()
const alter = defineModel<number | null>('alter', { default: null })
defineEmits<{ page: [ToolbarPage] }>()
const signs = [
  { alter: 1, label: '升号', glyph: '\uE262' },
  { alter: -1, label: '降号', glyph: '\uE260' },
  { alter: 0, label: '还原号', glyph: '\uE261' },
]
const last = computed(() => props.editor.state.note?.pitches.find(p=>p.id === props.editor.state.tone) ?? props.editor.state.note?.pitches.at(-1))
const linkable = computed(() => props.editor.canSlur)
function accidental(value: number) {
  if (props.editor.state.symbols) props.editor.writeSymbol(value === 0 ? 'natural' : value > 0 ? 'sharp' : 'flat')
  else if (props.expanded) alter.value = alter.value === value ? null : value
  else if (last.value) props.editor.setAccidental(value)
}

</script>

<template>
  <div class="nk-signs">
    <ToolControl v-for="sign in signs" :key="sign.label" :label="sign.label" :disabled="editor.state.single || (!expanded && !editor.state.symbols && !last)"
      :aria-pressed="expanded && !editor.state.symbols ? alter === sign.alter : undefined"
      :hint="editor.state.single ? '单线谱不输入变音记号' : !expanded && !editor.state.symbols && !last ? sign.label + ' · 请先选音' : undefined" @click="accidental(sign.alter)">
      <svg class="glyph" viewBox="0 0 30 36" aria-hidden="true">
        <text x="15" :y="sign.alter === -1 ? 21 : 18" font-size="26" text-anchor="middle">{{ sign.glyph }}</text>
      </svg>
    </ToolControl>
  </div>
  <ToolControl :label="editor.state.selection.count > 1 ? '选段连线' : '与下一音连线'" :disabled="!linkable" :hint="!linkable ? '连线需要前后两个音符' : undefined"
    :aria-pressed="!!editor.state.linked" @click="editor.toggleSlur()">
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M1 16 Q12 1 23 16 Q12 6 1 16" fill="currentColor"/></svg>
  </ToolControl>
  <ToolControl label="符号" :hint="editor.state.symbols ? '符号 · 休止符、力度、奏法与反复' : '符号 · 表情、奏法、反复、转调与变拍'" class="nk-picker" @click="$emit('page','marks')">
    <span>符</span>
  </ToolControl>
  <QuickMarks v-if="!expanded" :editor="editor" :tools="['dynamic','lyrics','tuplet']" @page="$emit('page', $event)" />
</template>
