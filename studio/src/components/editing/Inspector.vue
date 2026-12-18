<script setup lang="ts">
import { computed } from 'vue'
import { ChevronRight, Minus, Plus, X } from '@lucide/vue'
import { dynamics, markLabels, NotaGlyph, NotaPanel, pitchName, type Dynamic, type Notehead } from '@notakit/vue'
import { useStudio } from '../../composables/workspace'
import ScoreSettings from '../settings/ScoreSettings.vue'
import Lengths from './Lengths.vue'
import MeasureBreaks from './MeasureBreaks.vue'

const { editor, state, inspector, target, inspect, bar, voice, tone, displayAccidental, run, tool, request, showLibrary, popup, openSettings, section, copy, selectedBars, breakAfter } = useStudio()
const heads: [Notehead, string, string][] = [
  ['normal','普通','●'], ['x','叉形','×'], ['diamond','菱形','◆'], ['triangle','三角','▼'], ['square','方形','■'],
]
const accidentals = ['𝄫','♭','♮','♯','𝄪']
const lines = ['|','||','|]','|:',':|',':|:']
const count = computed(() => state.selection.count)
const multi = computed(() => count.value > 1)
const chord = computed(() => (state.note?.pitches.length ?? 0) > 1)
const finger = computed(() => editor.getFingers().find(p => p.id === tone.value?.id))
const marks = computed(() => editor.getMarks())
const page = computed(() => {
  if (bar.value !== undefined && (inspector.value === 'bar' || !state.note)) return 'bar'
  if (state.entering) return 'input'
  if (!state.note) return 'score'
  return 'note'
})
const heading = computed(() => {
  if (page.value === 'input') return '下一音'
  if (multi.value) return '多选'
  if (chord.value) return '和弦'
  if (tone.value) return '音符'
  if (state.note?.kind) return markLabels[state.note.kind] || '节奏音符'
  return '休止符'
})
const dynamic = computed(() => state.selectedNotes.some(n => n.dynamic !== state.note?.dynamic)
  ? 'mixed' : state.note?.dynamic ?? '')
const activeHead = computed(() => multi.value
  ? state.selectedPitches.every(p => p.head === state.selectedPitches[0]?.head) && (state.selectedPitches[0]?.head ?? 'normal')
  : tone.value?.head ?? 'normal')
const targetNames: Record<string, string> = {
  voices: '谱表与声部', tuplet: '连音组', notes: '音高与八度', playing: '倚音', harmony: '和声',
  rhythm: '节奏与连线', repeats: '反复与跳转', blanks: '留空与标注', bars: '小节线', tempo: '速度与表情',
  finger: '指法', annotation: '标记', metronome: '速度', barline: '小节线' }
function value(e: Event) { return (e.target as HTMLInputElement).value.trim() }
function done() { inspect('selection'); editor.focus() }
</script>

<template>
  <aside class="inspector" aria-label="属性检查器">
    <div class="tabs"><strong>属性</strong>
      <button v-if="section || target || (state.note && inspector === 'bar')" class="end" @click="done">返回选区</button>
      <button v-else class="end" @click="openSettings()">全谱</button>
    </div>
    <ScoreSettings v-if="section || (!target && page === 'score' && state.selectedBreak === undefined)" />
    <div v-else-if="target" class="scroll object-settings" :key="target.kind">
      <h2>{{ (target.markName && markLabels[target.markName]) || targetNames[target.kind] || target.category }}<small v-if="(target.bar ?? bar) != null">第 {{ (target.bar ?? bar!) + 1 }} 小节</small></h2>
      <template v-if="target.kind === 'barline' && target.bar !== undefined">
        <div class="pair">
          <button @click="request({kind:'key', bar:target.bar})">调号 {{ editor.getSignature(target).header.key }}</button>
          <button @click="request({kind:'time', bar:target.bar})">拍号 {{ editor.getSignature(target).header.time || '自由' }}</button>
        </div>
        <div class="pair"><button @click="copy(true, target.bar)">在后面复制本节</button></div>
        <MeasureBreaks v-if="!target.before" />
      </template>
      <NotaPanel :editor="editor" :request="target" hide-modes @close="done" />
    </div>
    <div v-else-if="state.selectedBreak !== undefined" class="scroll">
      <h2>{{ breakAfter === 'page' ? '强制分页' : '强制换行' }}<small>第 {{ state.selectedBreak + 1 }} 小节后</small></h2>
      <MeasureBreaks />
      <div class="pair"><button @click="run(editor.remove)"><X />{{ breakAfter === 'page' ? '删除分页' : '删除换行' }}</button></div>
    </div>
    <div v-else-if="page === 'bar' && bar !== undefined" class="scroll">
      <h2>第 {{ bar + 1 }} 小节<small>{{ editor.getMeasure(bar)?.count }} 个事件</small></h2>
      <label class="field">编号<input :value="editor.getBarNumber(bar)" :placeholder="String(bar+1)" @change="editor.setBarNumber(bar, value($event))" /></label>
      <div class="pair">
        <button @click="request({kind:'key', bar})">调号 {{ editor.getSignature({bar}).header.key }}</button>
        <button @click="request({kind:'time', bar})">拍号 {{ editor.getSignature({bar}).header.time || '自由' }}</button>
      </div>
      <div class="pair"><button @click="copy(true, bar)">在后面复制本节</button></div>
      <h3>右小节线</h3>
      <MeasureBreaks />
      <div class="segments standalone">
        <button v-for="line in lines" :key="line" :aria-label="markLabels[line]" :title="markLabels[line]"
          :aria-pressed="editor.getBarline(bar) === line" @click="run(() => editor.setBarline(bar!, line))"><NotaGlyph :name="line" /></button>
      </div>
      <div class="pair">
        <div class="split"><button @click="run(() => editor.insertBlankMeasures(1, bar))">后插空小节</button>
          <button aria-label="指定空小节数量" @click="popup = { kind: 'insert', insertAfter: bar, anchor: ($event.currentTarget as HTMLElement).getBoundingClientRect() }">⌄</button></div>
        <button :disabled="!editor.getMeasure(bar)?.count" @click="run(() => editor.clearMeasure(bar))">清空本节</button>
      </div>
      <div class="pair"><button @click="request({kind:'clef', bar})">更改谱号…</button><button @click="tool('repeats')">反复与跳转…</button></div>
    </div>
    <div v-else class="scroll">
      <h2>{{ heading }}
        <small v-if="page === 'input'">{{ state.chording ? '叠加和弦音' : '连续录入' }}</small>
        <small v-else-if="multi">{{ count }} 个事件</small>
        <small v-else-if="chord">{{ state.note?.pitches.length }} 个音</small>
      </h2>
      <div v-if="page === 'input'" class="entry-place">{{ !state.note ? '从空小节开始' : '接在当前音后' }} · {{ voice?.voiceLabel || '声部 1' }}</div>
      <div v-else class="crumb">
        <button @click="tool('voices')">{{ voice?.voiceLabel || '声部 1' }}</button>
        <template v-if="bar !== undefined"><ChevronRight /><button @click="inspect('bar')">第 {{ bar + 1 }} 小节</button></template>
      </div>
      <template v-if="page === 'note'">
        <div v-if="chord && !multi" class="tones">
          <button v-for="p in state.note?.pitches" :key="p.id" :aria-pressed="tone?.id === p.id" @click="run(() => editor.select(state.selected, false, p.id))">
            {{ pitchName(p) }}
          </button>
        </div>
        <h3 v-if="chord && !multi">当前音<small>{{ tone && pitchName(tone) }}</small></h3>
        <template v-if="!multi && tone">
          <div class="field">音高<div class="segments">
            <button aria-label="降低半音" @click="run(() => editor.transposePitch(-1))"><Minus /></button>
            <button title="音高与八度" @click="tool('notes')">{{ pitchName(tone) }}</button>
            <button aria-label="升高半音" @click="run(() => editor.transposePitch(1))"><Plus /></button>
          </div></div>
          <div class="field">变音<div class="segments">
            <button v-for="(name,i) in accidentals" :key="name" :aria-pressed="tone.alter === i-2 && (i!==2 || !!tone.natural)"
              @click="run(() => editor.setAccidental(i-2, i===2))">{{ name }}</button>
          </div></div>
          <div class="pair">
            <button :aria-pressed="tone.accidental === 'Force'" @click="displayAccidental('accidental')">强制显示变音</button>
            <button :aria-pressed="tone.accidental === 'Courtesy'" @click="displayAccidental('courtesy')">提示性变音</button>
          </div>
        </template>
        <div class="field" v-if="state.selectedPitches.length">符头<div class="segments">
          <button v-for="[head, name, icon] in heads" :key="head" :aria-label="name + '符头'" :title="name + '符头'"
            :aria-pressed="head === activeHead" @click="run(() => editor.setNotehead(head))">{{ icon }}</button>
        </div></div>
        <div v-if="!multi && tone" class="field">指法<div class="segments">
          <button v-for="n in 5" :key="n" :aria-pressed="finger?.text === String(n)" :aria-label="'指法 ' + n"
            @click="run(() => editor.setFinger(finger?.text === String(n) ? undefined : n, tone?.id))">{{ n }}</button>
        </div></div>
        <div v-if="!multi && !tone && (!state.note?.kind || state.note.kind === 'barRest')" class="pair">
          <button @click="run(() => editor.setRestHidden(state.selected,!state.note?.hidden))">{{ state.note?.hidden ? '显示休止符' : '隐藏休止符' }}</button>
        </div>
        <h3>{{ multi ? '批量修改' : chord ? '整个和弦' : '节奏与力度' }}</h3>
      </template>
      <div class="pair" v-if="multi"><button @click="copy(true)">在后面复制 {{ selectedBars ? selectedBars + ' 个小节' : count + ' 个音' }}</button></div>
      <div class="field duration-field">时值<Lengths compact /></div>
      <template v-if="page === 'note'">
        <label class="field">力度<select :value="dynamic" @change="run(() => editor.setDynamic((value($event) || undefined) as Dynamic | undefined))">
          <option disabled value="mixed">混合</option><option value="">未标记</option>
          <option v-for="d in dynamics" :key="d">{{ d }}</option>
        </select></label>
        <div v-if="!multi && editor.getStaves().length > 1" class="field">显示谱表
          <select :value="editor.getStaves().find(s => s.current)?.id" @change="run(() => editor.displayOnStaff(Number(value($event))))">
            <option v-for="s in editor.getStaves()" :key="s.id" :value="s.id">{{ s.label }}</option>
          </select>
        </div>
        <h3>奏法与标记 <button class="end" aria-label="添加奏法" @click="showLibrary('奏法与指法')"><Plus /></button></h3>
        <div v-if="!multi" class="applied">
          <button v-for="m in marks" :key="m.index" :title="'移除' + (markLabels[m.name] || '记号')"
            @click="run(() => editor.removeMark(m.index))">{{ markLabels[m.name] || '记号' }} {{ m.args[0] }} <X /></button>
        </div>
        <div class="pair"><button @click="tool('tuplet')">连音组</button><button @click="showLibrary('和声')">和声</button></div>
        <div v-if="chord && !multi" class="pair">
          <button @click="run(() => editor.deleteTone(state.note!.pitches.indexOf(tone!)))">移除 {{ pitchName(tone!) }}</button>
        </div>
      </template>
      <div v-else class="pair"><button @click="run(() => editor.setEntering(false))">结束录入</button></div>
    </div>
  </aside>
</template>
