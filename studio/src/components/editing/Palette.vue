<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChevronRight, LockKeyhole, PanelTopOpen, Search, X } from '@lucide/vue'
import { dynamics, markCatalog, markLabels, NotaGlyph, ornaments, type Dynamic, type ToolRequest } from '@notakit/vue'
import { useStudio } from '../../composables/workspace'

const { editor, state, settings, run, tool, notify, voices, panels, playback } = useStudio()
const structure = ref(false)
const query = ref('')
const groups: Record<string, string[]> = {
  get 常用() { return settings.favorites },
  力度: ['pp','p','mp','mf','f','ff','cresc*','dim*'],
  奏法: ['staccato','tenuto','accent','marcato','upBow','downBow','breath','staccatissimo'],
  装饰音: ['trill','mordent','invertedMordent','turn','invertedTurn','arpeggio','pedal','pedalUp'],
  节奏与连线: ['tie','slur*','phrase*','tuplet','doubleDot','rhythm','barRest','tempo'],
  谱号与小节线: ['toKey','toTime','toClef','tempo','|','||','|]','repeatBar'],
  反复与跳转: ['|:',':|',':|:','segno','coda','repeatBar'],
  和声与歌词: ['chord','lyrics','finger','text'],
}
const more: Record<string, ToolRequest['kind']> = {
  常用:'marks', 力度:'dynamic', 奏法:'playing', 装饰音:'playing', 节奏与连线:'rhythm',
  谱号与小节线:'bars', 反复与跳转:'repeats', 和声与歌词:'harmony',
}
const label = (name: string) => markLabels[name] || name
const glyphs = new Set([...Object.entries(groups).filter(([name]) => name !== '常用').flatMap(([, names]) => names),
  ...dynamics, ...Object.keys(ornaments)])
const catalog = new Map(Object.entries(markCatalog).flatMap(([category, entries]) =>
  Object.keys(entries).map(name => [name, category] as const)))
const collapsed = ref(new Set(Object.keys(groups).slice(3)))
const results = computed<Record<string, string[]>>(() => {
  const text = query.value.trim().toLowerCase()
  if (!text) return settings.recent.length ? { 最近使用: settings.recent, ...groups } : groups
  const names = new Set([...glyphs, ...catalog.keys()])
  return { 搜索结果: [...names].filter(n => (label(n) + ' ' + n).toLowerCase().includes(text)
    || Object.entries(groups).some(([g, keys]) => g.includes(text) && keys.includes(n))) }
})
const direct = new Set<string>(dynamics)
const single = new Set(['accent','marcato','staccato','staccatissimo','tenuto','fermata','rhythm','doubleDot'])
const marks = computed(() => editor.getMarks())
const links = { toKey: 'key', toTime: 'time', toClef: 'clef' } as const
function remember(name: string) {
  settings.recent = [name, ...settings.recent.filter(x => x !== name)].slice(0, 4)
}
function apply(name: string) {
  if (name === 'tuplet' || name === 'lyrics' || name === 'finger') return tool(name)
  if (name === 'tempo') return tool('metronome')
  if (!glyphs.has(name) || name === 'text' || name === 'chord') {
    return panels.open({ kind: 'marks', category: catalog.get(name), markName: name, singleCategory: true })
  }
  const signature = links[name as keyof typeof links]
  if (signature) return panels.open({ kind: signature, at: state.note ? state.selected : undefined })
  if (!state.note) return notify('请先在谱面上选音')
  const range = name.endsWith('*')
  if (range && (!state.selection.contiguous || !state.sameLane || state.selection.count < 2)) {
    return notify('请按住 Shift 在同一声部连续选择两个或更多音符')
  }
  if (state.selection.count > 1 && !range && !single.has(name) && !direct.has(name)) return notify('请只选一个起始音')
  run(() => {
    const existing = marks.value.find(m => m.name === name)
    if (existing && !range && state.selection.count === 1 && name !== 'tie') return editor.removeMark(existing.index)
    const changed = direct.has(name) ? editor.setDynamic(name as Dynamic) :
      editor.setMark(name.replace(/\*$/, ''), [], range)
    if (changed) remember(name)
    return changed
  })
}
</script>

<template>
  <aside class="palette" aria-label="左侧面板">
    <div class="tabs">
      <button :aria-pressed="!structure" @click="structure = false">符号库</button>
      <button :aria-pressed="structure" @click="structure = true">结构</button>
      <button class="end" aria-label="浮动符号面板" title="浮动符号面板" @click="tool('marks')"><PanelTopOpen /></button>
    </div>
    <div class="scroll" v-if="!structure">
      <label class="search"><Search /><input v-model="query" placeholder="搜索符号" aria-label="搜索符号" @keydown.esc="query = ''; editor.focus()" />
        <button v-if="query" aria-label="清除搜索" @click="query = ''"><X /></button>
      </label>
      <section v-for="(names, group) in results" :key="group" class="group">
        <div class="group-title">
          <button @click="collapsed.has(group) ? collapsed.delete(group) : collapsed.add(group)" :aria-expanded="!collapsed.has(group)">
            <ChevronRight :class="{ rotate: !collapsed.has(group) }" />{{ group }}
          </button>
          <button v-if="more[group]" class="end more" :aria-label="'更多' + group" :title="'更多' + group" @click="tool(more[group])">•••</button>
        </div>
        <div v-if="!collapsed.has(group)" class="symbols">
          <button v-for="name in names" :key="name" :aria-label="label(name)" :title="label(name)" @contextmenu="editor.onSymbolContextMenu?.(name, $event)"
            :aria-pressed="state.note?.dynamic === name || marks.some(m => m.name === name)"
            @mousedown.prevent @click="apply(name)">
            <NotaGlyph :size="34" v-if="glyphs.has(name) && name !== 'text'" :name="name" />
            <span v-else-if="name === 'text'">T</span><span v-else class="symbol-name">{{ label(name) }}</span>
          </button>
        </div>
        <p v-if="!names.length">{{ group === '常用' ? '右键符号可添加到常用' : '没有匹配的符号' }}</p>
      </section>
    </div>
    <div v-else class="scroll tree">
      <button :aria-pressed="!state.lane" @click="run(() => editor.setLane(''))">全部声部</button>
      <template v-for="(row, i) in voices" :key="row.voice">
        <strong v-if="!i || row.part !== voices[i-1].part">{{ row.partLabel }}</strong>
        <span v-if="!i || row.staff !== voices[i-1].staff">{{ row.staffLabel }}</span>
        <div class="voice">
          <button :title="row.label" :aria-pressed="state.lane === row.lane" :disabled="!row.lane" @click="run(() => editor.setLane(row.lane === state.lane ? '' : row.lane!))">
            <LockKeyhole v-if="state.lane === row.lane" /><span>{{ row.voiceLabel }} {{ row.absent ? '（缺席）' : '' }}</span>
          </button>
          <button title="独奏" :aria-label="row.label + ' 独奏'" :aria-pressed="!!playback.mix.get(row.voice)?.solo" @click="run(() => playback.setVoice(row.voice,'solo'))">S</button>
          <button title="静音" :aria-label="row.label + ' 静音'" :aria-pressed="!!playback.mix.get(row.voice)?.mute" @click="run(() => playback.setVoice(row.voice,'mute'))">M</button>
        </div>
      </template>
      <button @click="tool('voices')">管理谱表与声部…</button>
    </div>
  </aside>
</template>
