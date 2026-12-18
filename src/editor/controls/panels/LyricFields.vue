<script setup lang="ts">
import { pitchName, useNotaPanels, type NotaEditorInstance } from '../../api'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { ChevronLeft, ChevronRight, Plus } from '@lucide/vue'
import { shortcuts } from '../../keyboard/shortcuts'
import ToolControl from '../ToolControl.vue'

const props = defineProps<{ editor: NotaEditorInstance }>()
const { remember } = useNotaPanels(props.editor).tools
const strip = ref<HTMLElement>()
const verse = ref(1)
const line = computed(() => props.editor.state.lyrics)
const position = computed(() => line.value.findIndex(t => t.index === props.editor.state.selected))
const rows = ref(1)
const verses = computed(() => line.value.reduce((n, t) => Math.max(n, t.note.lyrics.length), rows.value))
const spanOptions = computed(() => {
  const current = line.value[position.value]
  if (!current) return []
  const ids = new Set(props.editor.lyricTargets(current.note.id, verse.value).ends)
  return line.value.filter(item => ids.has(item.note.id))
})
function inline() {
  useNotaPanels(props.editor).close()
  nextTick(() => props.editor.editLyrics(verse.value))
}
function addVerse() {
  rows.value = verses.value + 1
  go(Math.max(0, position.value), rows.value)
}

// 清空本段最后一个字时保持原来的编辑行和焦点。
watch(verses, count => { rows.value = count }, { immediate: true })
function reveal() {
  const el = strip.value
  const active = el?.querySelector<HTMLElement>('.current')
  if (!el || !active) return
  const left = active.offsetLeft - el.scrollLeft
  if (left < 0 || left + active.offsetWidth > el.clientWidth)
    el.scrollLeft = active.offsetLeft - (el.clientWidth - active.offsetWidth) / 2
}
function focus() {
  reveal()
  const input = strip.value?.querySelectorAll('input')[verse.value - 1]
  input?.focus({ preventScroll: true })
  input?.select()
  input?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
}
function go(i: number, row = verse.value) {
  const item = line.value[i]
  if (!item) return
  verse.value = row
  props.editor.select(item.index)
  nextTick(focus)
}
function update(event: Event, row: number) {
  const note = props.editor.state.note
  if (!note || (event as InputEvent).isComposing) return
  const text = (event.target as HTMLInputElement).value
  if ((note.lyrics[row - 1] ?? '') === text) return
  const lyrics = note.lyrics.slice()
  lyrics[row - 1] = text
  if (props.editor.setLyrics(lyrics)) remember('lyrics')
}
function enter(event: KeyboardEvent) {
  if (event.isComposing || event.keyCode === 229) return
  const next = position.value + (event.shiftKey ? -1 : 1)
  if (line.value[next]) {
    event.preventDefault()
    go(next)
  } else if (event.key === 'Tab') {
    const row = verse.value + (event.shiftKey ? -1 : 1)
    if (row < 1 || row > verses.value) return
    event.preventDefault()
    go(event.shiftKey ? line.value.length - 1 : 0, row)
  } else event.preventDefault()
}
const resize = new ResizeObserver(reveal)
onUnmounted(() => resize.disconnect())
watch(strip, el => {
  resize.disconnect()
  if (el) resize.observe(el)
})
watch(position, reveal, { flush: 'post' })
onMounted(() => {
  if (position.value < 0) go(0)
  else {
    props.editor.select(props.editor.state.selected)
    focus()
  }
})
</script>

<template>
  <div class="nk-switch-head lyric-head">
    <button type="button" class="inline" :disabled="position < 0" @click="inline">
      谱内填词 <kbd aria-hidden="true">{{ shortcuts.command('L') }}</kbd>
    </button>
    <div class="steps">
      <select v-if="position >= 0 && editor.state.note?.lyrics[verse-1]" aria-label="一字多音"
        :value="editor.getLyricEnd(editor.state.selected, verse)"
        @change="editor.setLyricEnd(editor.state.selected, verse, Number(($event.target as HTMLSelectElement).value))">
        <option v-for="(item, i) in spanOptions" :key="item.index" :value="item.index">
          {{ i ? '唱 ' + (i + 1) + ' 个音' : '单音' }}
        </option>
      </select>
      <select v-if="editor.state.note?.lyrics[verse-1]" aria-label="歌词词内位置"
        :value="editor.getLyricPosition(editor.state.selected, verse)"
        @change="editor.setLyricPosition(editor.state.selected, verse, ($event.target as HTMLSelectElement).value)">
        <option value="">词内位置</option><option value="single">独立</option>
        <option value="begin">词首</option><option value="middle">词中</option><option value="end">词尾</option>
      </select>
      <ToolControl label="新增段落" :disabled="!line.length || verses >= 65535" @click="addVerse"><Plus /></ToolControl>
      <ToolControl label="上一音" shortcut="Shift Tab" :disabled="position <= 0" @click="go(position - 1)">
        <ChevronLeft />
      </ToolControl>
      <ToolControl label="下一音" shortcut="Tab" :disabled="position + 1 >= line.length" @click="go(position + 1)">
        <ChevronRight />
      </ToolControl>
    </div>
  </div>
  <section class="verses" aria-label="逐音填词">
    <template v-if="line.length">
      <div class="verse-labels" aria-hidden="true">
        <span v-for="row in verses" :key="row">第{{ row }}段</span>
      </div>
      <div class="syllables" ref="strip">
        <div v-for="({ note }, i) in line" :key="note.id" class="column" :class="{ current: i === position }">
          <span>{{ note.pitches.map(pitchName).join('·') || 'X' }}</span>
          <template v-for="row in verses" :key="row">
            <input v-if="i === position" :aria-label="'第' + row + '段'" :tabindex="row === verse ? 0 : -1" :value="note.lyrics[row - 1] ?? ''"
              placeholder="填词" autocomplete="off" enterkeyhint="next"
              @focus="verse = row" @input="update($event, row)" @compositionend="update($event, row)"
              @keydown.enter="enter" @keydown.tab="enter" />
            <button v-else type="button" tabindex="-1" :aria-label="'第 ' + (i + 1) + ' 音，第 ' + row + ' 段'"
              @click="go(i, row)">{{ note.lyrics[row - 1] }}</button>
          </template>
        </div>
      </div>
    </template>
    <span v-else>请先在谱面上录入音符</span>
  </section>
</template>

<style scoped>
.lyric-head, .steps { flex-wrap: wrap }
.inline { color: var(--nk-accent); white-space: nowrap; font-size: 13px }
.inline kbd { font: inherit; color: var(--nk-muted); border: 1px solid var(--nk-line); border-radius: 4px; padding: 0 4px }
.steps select { font:inherit; font-size:12px; max-width:7em; border:1px solid var(--nk-line); border-radius:6px; color:var(--nk-text); background:var(--nk-surface) }
.steps { margin-left: auto; display: flex; gap: 3px }
.verses { display: flex; gap: 8px; align-items: start; max-height: 190px; overflow-y: auto; color: var(--nk-muted) }
.verse-labels, .column { display: grid; grid-auto-rows: 38px; gap: 5px; align-items: center }
.verse-labels { flex: none; padding: 32px 0 0 4px; font-size: 13px }
.syllables { flex: 1; display: flex; gap: 5px; min-width: 0; overflow-x: auto; scrollbar-width: thin; position: relative; padding: 2px }
.column { flex: 1 0 54px; min-width: 0; max-width: 84px; grid-template-rows: 25px; grid-template-columns: minmax(0,1fr) }
.column > span { font: 600 14px NotaTinos, serif; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: center }
.column.current { flex-basis: 76px; max-width: 132px; color: var(--nk-accent) }
.column button, .column input {
  height: 38px; width: 100%; min-width: 0; padding: 0 5px; text-align: center; font-weight: 400;
  font-family: inherit; font-size: 16px; color: var(--nk-text); border-radius: 6px;
  background: var(--nk-surface); border: 1px solid transparent; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.column input { background: var(--nk-accent-soft); caret-color: var(--nk-accent) }
.column input:focus { background: var(--nk-surface); border-color: var(--nk-accent); outline: none; box-shadow: 0 0 0 2px var(--nk-accent-soft) }
.column input::placeholder { color: var(--nk-muted); font-size: 13px }
</style>
