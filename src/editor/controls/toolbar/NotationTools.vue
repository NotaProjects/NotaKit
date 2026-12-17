<script setup lang="ts">
import { Delete, PenLine, Undo2, Redo2, CircleHelp, Keyboard, PanelTop, SlidersHorizontal } from '@lucide/vue'
import { type ToolbarPage, type NotaEditorInstance } from '../../api'
import { shortcuts } from '../../keyboard/shortcuts'
import RhythmNoteKey from '../glyphs/RhythmNoteKey.vue'
import ToolControl from '../ToolControl.vue'
import RhythmKeys from '../../keyboard/RhythmKeys.vue'
import RestKey from '../../keyboard/RestKey.vue'
import QuickMarks from './QuickMarks.vue'
import NoteEdits from './NoteEdits.vue'
import SoftKeyboard from '../../keyboard/SoftKeyboard.vue'
import '../../styles/tools.css'

defineProps<{ editor: NotaEditorInstance; numeric: boolean; expanded: boolean; primary: boolean; switchable?: boolean }>()
defineEmits<{ keyboard: []; page: [ToolbarPage] }>()
</script>

<template>
  <div :class="expanded ? 'nk-keyboard' : 'nk-tools'" role="group" :aria-label="expanded ? '软键盘' : '工具栏'">
    <div v-if="primary" class="nk-actions">
      <ToolControl
        label="撤销"
        :shortcut="shortcuts.undo"
        aria-keyshortcuts="Control+Z Meta+Z"
        :disabled="!editor.canUndo"
        @click="editor.undo()"
        ><Undo2
      /></ToolControl>
      <ToolControl
        label="重做"
        :shortcut="shortcuts.redo"
        aria-keyshortcuts="Control+Shift+Z Meta+Shift+Z"
        :disabled="!editor.canRedo"
        @click="editor.redo()"
        ><Redo2
      /></ToolControl>
      <ToolControl
        label="连续录入"
        :disabled="editor.state.symbols"
        :aria-pressed="editor.state.entering"
        :aria-keyshortcuts="editor.state.symbols ? undefined : 'N'"
        :hint="editor.state.symbols ? '直接点符号即可连续输入' : editor.state.entering ? '退出连续录入' : undefined"
        :shortcut="editor.state.symbols ? undefined : editor.state.entering ? 'Esc' : 'N'"
        @click="editor.setEntering(!editor.state.entering)"
      ><PenLine /></ToolControl>
      <ToolControl
        v-if="!editor.state.symbols && !editor.state.single"
        label="和弦输入"
        :aria-pressed="!!editor.state.chording"
        :disabled="!editor.canToggleChord"
        :hint="editor.state.selection.count > 1 ? '请先选择一个音组' : editor.state.chording ? '退出和弦输入' : '和弦输入（在同一拍叠音）'"
        @click="editor.setChordMode(!editor.state.chording)"
      >
        <svg class="glyph" viewBox="0 0 30 36" aria-hidden="true">
          <text v-for="y in [13, 19, 25]" :key="y" x="14" :y="y" text-anchor="middle" font-size="23">&#xE0A4;</text>
          <path d="M17 25V5" stroke="currentColor" style="stroke-width:1" />
        </svg>
      </ToolControl>
    </div>
    <div v-if="primary" class="nk-access">
      <ToolControl
        label="退格"
        aria-keyshortcuts="Backspace"
        :shortcut="shortcuts.backspace"
        :disabled="!editor.canRemove"
        :hint="editor.state.symbols ? '退格（删除左侧符号）' : '退格（删除选中音）'"
        @click="editor.remove()"
      ><Delete /></ToolControl>
      <ToolControl label="谱面设置" hint="谱式、缩放与谱面设置" @click="$emit('page', 'display')"
        ><SlidersHorizontal
      /></ToolControl>
      <ToolControl v-if="switchable" :label="expanded ? '切换到工具栏' : '切换到软键盘'" @click="$emit('keyboard')">
        <PanelTop v-if="expanded" /><Keyboard v-else />
      </ToolControl>
      <ToolControl label="操作帮助" @click="$emit('page', 'help')">
        <CircleHelp />
      </ToolControl>
    </div>
    <div v-if="!expanded" class="nk-notation">
      <div class="nk-rhythm"><RhythmKeys :editor="editor" /></div>
      <div class="nk-unpitched">
        <RestKey :numeric="numeric" :editor="editor" />
        <RhythmNoteKey :editor="editor" :numeric="numeric" />
      </div>
      <NoteEdits :editor="editor" @page="$emit('page', $event)" />
      <div class="nk-quick"><QuickMarks :editor="editor" :tools="['tempo','playing','repeats','blanks']" @page="$emit('page', $event)" /></div>
    </div>
    <SoftKeyboard
      v-else
      :editor="editor"
      :numeric="numeric"
      @page="$emit('page', $event)"
    />
  </div>
</template>
