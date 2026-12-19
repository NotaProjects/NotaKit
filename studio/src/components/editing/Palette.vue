<script setup lang="ts">
import { computed, ref, nextTick, watch } from 'vue'
import { ArrowUpRight, ChevronRight, LockKeyhole, Search, X } from '@lucide/vue'
import { instruments, InstrumentSelect, expressions, dynamics, markCatalog, markLabels, NotaGlyph, ornaments, type Dynamic } from '@notakit/vue'
import { useStudio } from '../../composables/workspace'

const props = defineProps<{ floating?: boolean; initial?: string }>()
const { editor, state, settings, run, tool, notify, voices, request, playback, library, floatPalette, displayAccidental, copy, selectedBars, bar } = useStudio()
const instrumentName = (id?: string) => instruments.find(item => item.id === id)?.name ?? id ?? '播放器默认'
const structure = ref(false)
const query = ref('')
const scroll = ref<HTMLElement>()
const expanded = ref(props.initial ?? '')
const catalog = new Map(Object.entries(markCatalog).flatMap(([category, entries]) =>
  Object.keys(entries).map(name => [name, category] as const)))
const category = (key: string) => Object.keys(markCatalog[key] ?? {})
const ornamentNames = ['trill','mordent','invertedMordent','turn','invertedTurn','arpeggio','grace*','afterGrace*']
const signatureGroup = '调号、拍号与谱号'
const groups: Record<string, string[]> = {
  get 常用() { return settings.favorites },
  力度: ['pp','p','mp','mf','f','ff','cresc*','dim*', ...dynamics.filter(d => !['pp','p','mp','mf','f','ff'].includes(d))],
  奏法与指法: ['staccato','tenuto','accent','marcato','upBow','downBow','breath','staccatissimo',
    ...category('奏法与装饰').filter(n => !ornamentNames.includes(n) &&
      !['staccato','tenuto','accent','marcato','upBow','downBow','breath','staccatissimo'].includes(n))],
  装饰音: ornamentNames,
  速度与表情: category('速度与表情').filter(n => !['cresc*','dim*','text','below'].includes(n)),
  节奏与连线: ['tuplet', ...category('节奏与连线')],
  [signatureGroup]: ['toKey','toTime','toClef'],
  小节线: ['|','||','|]','!dashedBar','!hiddenBar'],
  反复与跳转: category('反复与跳转').filter(n => n !== 'copy*'),
  和声: ['chord','roman','function','figures'],
  歌词与文字: ['lyrics','lyric*','text','below'],
  留空与标注: category('留空与标注').filter(n => !['accidental','courtesy'].includes(n)),
}
const label = (name: string) => markLabels[name] || name
const glyphs = new Set<string>([...dynamics, ...Object.keys(ornaments), 'cresc*','dim*','staccato','tenuto','accent','marcato',
  'upBow','downBow','breath','staccatissimo','pedal','pedalUp','fermata','tie','slur*','phrase*','tuplet','doubleDot','rhythm',
  'barRest','toKey','toTime','toClef','tempo','|','||','|]','|:',':|',':|:','segno','coda','repeatBar','lyrics','finger'])
const collapsed = ref(new Set(Object.keys(groups).slice(3).filter(group => group !== props.initial)))
let previousScroll = 0
function more(group: string) {
  if (!expanded.value) previousScroll = scroll.value?.scrollTop ?? 0
  expanded.value = group
  if (group) collapsed.value.delete(group)
  nextTick(() => { if (scroll.value) scroll.value.scrollTop = group ? 0 : previousScroll })
}
watch(library, current => {
  if (!current || props.floating) return
  structure.value = false
  query.value = ''
  more(current.group)
  if (!current.group) nextTick(() => scroll.value?.querySelector('input')?.focus())
})
const results = computed<Record<string, string[]>>(() => {
  const text = query.value.trim().toLowerCase()
  if (!text) {
    if (expanded.value && groups[expanded.value]) return { [expanded.value]: groups[expanded.value] }
    const visible: Record<string, string[]> = {}
    visible.常用 = groups.常用
    if (settings.recent.length) visible.最近使用 = settings.recent
    for (const [name, entries] of Object.entries(groups)) visible[name] = name === '常用' ? entries : entries.slice(0, 8)
    return visible
  }
  const names = new Set([...Object.values(groups).flat(), 'accidental','courtesy'])
  return { 搜索结果: [...names].filter(n => (label(n) + ' ' + n + (n === 'tempo' ? ' bpm' : '')).toLowerCase().includes(text)
    || Object.entries(groups).some(([g, keys]) => g.includes(text) && keys.includes(n))) }
})
const direct = new Set<string>(dynamics)
const simple = new Set([...Object.keys(expressions), 'leftHand','rightHand','fermataBelow','caesura','breakBeam','pickup',
  'blank','skip','blankBar','repeatBeat','!hiddenBar','!dashedBar'])
const single = new Set(['accent','marcato','staccato','staccatissimo','tenuto','fermata','rhythm','doubleDot'])
const marks = computed(() => editor.getMarks())
const links = { toKey: 'key', toTime: 'time', toClef: 'clef' } as const
function remember(name: string) {
  settings.recent = [name, ...settings.recent.filter(x => x !== name)].slice(0, 4)
}
function apply(name: string) {
  if (name === 'tuplet' || name === 'lyrics' || name === 'finger') return tool(name)
  if (name === 'tempo') return tool('metronome')
  if (name === 'copy*') return copy(true)
  if (name === 'accidental' || name === 'courtesy') return displayAccidental(name)
  if (!glyphs.has(name) && !simple.has(name)) {
    return request({ kind: 'marks', category: catalog.get(name), markName: name, singleCategory: true })
  }
  const signature = links[name as keyof typeof links]
  if (signature) {
    if (!state.position) return notify('请先选择变化开始的小节')
    return request({ kind: signature, bar: state.position.bar })
  }
  if (!state.note && name === 'blankBar') return run(() => editor.setMark(name))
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
  <aside class="palette" :aria-label="floating ? '浮动符号库' : '左侧面板'">
    <div v-if="!floating" class="tabs">
      <button :aria-pressed="!structure" @click="structure = false">符号库</button>
      <button :aria-pressed="structure" @click="structure = true">结构</button>
      <button class="end" aria-label="浮动符号面板" title="浮动符号面板" @click="floatPalette(expanded || '全部符号')"><ArrowUpRight aria-hidden="true" /></button>
    </div>
    <div class="scroll" ref="scroll" v-if="!structure">
      <div v-if="expanded && !initial" class="group-title">
        <button @click="more('')">‹　全部分类</button>
      </div>
      <label class="search"><Search /><input v-model="query" placeholder="搜索符号" aria-label="搜索符号" @keydown.esc="!$event.isComposing && (query = '', editor.focus())"  />
        <button v-if="query" aria-label="清除搜索" @click="query = ''"><X /></button>
      </label>
      <div v-if="query.includes('复制')" class="copy-results">
        <button :disabled="!state.selection.count && !selectedBars" @click="copy()">复制到乐谱剪贴板</button>
        <button :disabled="!state.selection.count && bar == null" @click="state.selection.count > 1 || selectedBars ? copy(true) : copy(true, bar)">在后面复制{{ selectedBars || state.selection.count <= 1 ? '小节' : '选段' }}</button>
        <button @click="apply('repeatBar')">重复前一小节记号</button>
      </div>
      <section v-for="(names, group) in results" :key="group" class="group">
        <div class="group-title">
          <button @click="collapsed.has(group) ? collapsed.delete(group) : collapsed.add(group)" :aria-expanded="!collapsed.has(group)">
            <ChevronRight :class="{ rotate: !collapsed.has(group) }" />{{ group }}
          </button>
          <button v-if="!expanded && groups[group]" class="end more" :aria-label="'更多' + group" :title="'更多' + group" @click="more(group)">•••</button>
        </div>
        <div v-if="!collapsed.has(group)" class="symbols" :class="{ signatures: group === signatureGroup }">
          <button v-for="name in names" :key="name" :aria-label="label(name)" :title="label(name)" @contextmenu="editor.onSymbolContextMenu?.(name, $event)"
            :aria-pressed="state.note?.dynamic === name || marks.some(m => m.name === name)"
            @mousedown.prevent @click="apply(name)">
            <NotaGlyph :size="34" v-if="glyphs.has(name) && name !== 'text'" :name="name" />
            <span v-else-if="name === 'text'">T</span><span v-else class="symbol-name">{{ label(name) }}</span>
          </button>
        </div>
        <p v-if="!names.length && !query.includes('复制')">{{ group === '常用' ? '右键符号可添加到常用' : '没有匹配的符号' }}</p>
        <div class="special-tools" v-if="expanded === group && !query">
          <button v-if="group === '装饰音'" @click="tool('playing')">倚音设置…</button>
          <button v-if="group === '节奏与连线'" @click="tool('rhythm')">休止与节奏工具…</button>
          <button v-if="group === '反复与跳转'" @click="tool('repeats')">管理反复段…</button>
          <button v-if="group === '留空与标注'" @click="tool('blanks')">固定拍位标记…</button>
        </div>
      </section>
    </div>
    <div v-else class="scroll tree">
      <button :aria-pressed="!state.lane" @click="run(() => editor.setLane(''))">全部声部</button>
      <template v-for="(row, i) in voices" :key="row.voice">
        <template v-if="!i || row.part !== voices[i-1].part">
          <strong>{{ row.partLabel }}</strong>
          <InstrumentSelect :aria-label="row.partLabel + ' 乐器'" :value="row.partInstrument" fallback="播放器默认"
            @choose="editor.setInstrument('part', row, $event)" />
        </template>
        <span v-if="!i || row.staff !== voices[i-1].staff">{{ row.staffLabel }}</span>
        <div class="voice">
          <button :title="row.label" :aria-pressed="state.lane === row.lane" :disabled="!row.lane" @click="run(() => editor.setLane(row.lane === state.lane ? '' : row.lane!))">
            <LockKeyhole v-if="state.lane === row.lane" /><span>{{ row.voiceLabel }} {{ row.absent ? '（缺席）' : '' }}</span>
          </button>
          <button title="独奏" :aria-label="row.label + ' 独奏'" :aria-pressed="!!playback.mix.get(row.voice)?.solo" @click="run(() => playback.setVoice(row.voice,'solo'))">S</button>
          <button title="静音" :aria-label="row.label + ' 静音'" :aria-pressed="!!playback.mix.get(row.voice)?.mute" @click="run(() => playback.setVoice(row.voice,'mute'))">M</button>
        </div>
        <InstrumentSelect class="voice-instrument" :aria-label="row.label + ' 乐器'" :value="row.voiceInstrument"
          :fallback="'跟随分部 · ' + instrumentName(row.partInstrument)" @choose="editor.setInstrument('voice', row, $event)" />
      </template>
      <button @click="tool('voices')">管理谱表与声部…</button>
    </div>
  </aside>
</template>
