<script setup lang="ts">
import { computed } from 'vue'
import { ChevronRight, Minus, Plus, X } from '@lucide/vue'
import { dynamics, markLabels, NotaGlyph, NotaPanel, pitchName, type Dynamic, type Notehead } from '@notakit/vue'
import { modes, useStudio } from '../../composables/workspace'
import Lengths from './Lengths.vue'
import MeasureBreaks from './MeasureBreaks.vue'

defineEmits<{ settings: [section?: 'fonts'] }>()
const { editor, state, inspector, target, inspect, bar, voice, tone, run, tool, panels, breakAfter } = useStudio()
const header = computed(() => editor.getHeader())
const fields = { title:'标题', subtitle:'副标题', composer:'作曲', lyricist:'作词', arranger:'编曲', credit:'署名' }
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
  if (inspector.value === 'score') return 'score'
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
const targetNames: Record<string, string> = { finger: '指法', annotation: '标记', metronome: '速度', barline: '小节线' }
function value(e: Event) { return (e.target as HTMLInputElement).value.trim() }
function done() { inspect('selection'); editor.focus() }
</script>

<template>
  <aside class="inspector" aria-label="属性检查器">
    <div class="tabs"><strong>属性</strong>
      <button v-if="state.note && (target || inspector !== 'selection')" class="end" @click="done">返回选区</button>
      <button v-else class="end" @click="inspect('score')">全谱</button>
    </div>
    <div v-if="target" class="scroll">
      <h2>{{ targetNames[target.kind] }}<button aria-label="关闭对象属性" @click="done"><X /></button></h2>
      <MeasureBreaks v-if="target.kind === 'barline' && !target.before" />
      <NotaPanel :editor="editor" :request="target" hide-modes @close="done" />
    </div>
    <div v-else-if="page === 'score'" class="scroll">
      <h2>全谱<small>{{ state.barCount }} 小节</small></h2>
      <h3>谱头</h3>
      <label v-for="(label, field) in fields" :key="field" class="field">{{ label }}
        <input :value="header[field] || ''" @change="editor.setHeader({ [field]: value($event) || null })" @keydown.enter="editor.focus()" />
      </label>
      <h3>乐谱设置</h3>
      <div class="field">谱式<button @click="$emit('settings')">{{ modes[editor.mode as keyof typeof modes] }} <ChevronRight /></button></div>
      <div class="pair"><button @click="tool('key')">调号 {{ editor.getSignature().header.key }}</button>
        <button @click="tool('time')">拍号 {{ editor.getSignature().header.time || '自由' }}</button></div>
      <div class="pair"><button @click="tool('clef')">谱号</button><button @click="tool('voices')">谱表与声部</button></div>
      <div class="pair"><button @click="$emit('settings')">页面设置</button><button @click="$emit('settings','fonts')">字体</button></div>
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
        <button @click="panels.open({kind:'key', bar})">调号 {{ editor.getSignature({bar}).header.key }}</button>
        <button @click="panels.open({kind:'time', bar})">拍号 {{ editor.getSignature({bar}).header.time || '自由' }}</button>
      </div>
      <h3>右小节线</h3>
      <MeasureBreaks />
      <div class="segments standalone">
        <button v-for="line in lines" :key="line" :aria-label="markLabels[line]" :title="markLabels[line]"
          :aria-pressed="editor.getBarline(bar) === line" @click="run(() => editor.setBarline(bar!, line))"><NotaGlyph :name="line" /></button>
      </div>
      <div class="pair">
        <button @click="run(() => editor.insertBlankMeasures(1, bar))">后插空小节</button>
        <button :disabled="!editor.getMeasure(bar)?.count" @click="run(() => editor.clearMeasure(bar))">清空本节</button>
      </div>
      <div class="pair"><button @click="tool('bars')">小节与谱号…</button><button @click="tool('repeats')">反复与跳转…</button></div>
    </div>
    <div v-else class="scroll">
      <h2>{{ heading }}
        <small v-if="page === 'input'">{{ state.chording ? '叠加和弦音' : '连续录入' }}</small>
        <small v-else-if="multi">{{ count }} 个事件</small>
        <small v-else-if="chord">{{ state.note?.pitches.length }} 个音</small>
      </h2>
      <div class="crumb">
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
      <div class="field duration-field">时值<Lengths compact /></div>
      <template v-if="page === 'note'">
        <label class="field">力度<select :value="dynamic" @change="run(() => editor.setDynamic((value($event) || undefined) as Dynamic | undefined))">
          <option disabled value="mixed">多个值</option><option value="">未标记</option>
          <option v-for="d in dynamics" :key="d">{{ d }}</option>
        </select></label>
        <div v-if="!multi && editor.getStaves().length > 1" class="field">显示谱表
          <select :value="editor.getStaves().find(s => s.current)?.id" @change="run(() => editor.displayOnStaff(Number(value($event))))">
            <option v-for="s in editor.getStaves()" :key="s.id" :value="s.id">{{ s.label }}</option>
          </select>
        </div>
        <h3>奏法与标记 <button class="end" aria-label="添加奏法" @click="tool('playing')"><Plus /></button></h3>
        <div v-if="!multi" class="applied">
          <button v-for="m in marks" :key="m.index" :title="'移除' + (markLabels[m.name] || '记号')"
            @click="run(() => editor.removeMark(m.index))">{{ markLabels[m.name] || '记号' }} {{ m.args[0] }} <X /></button>
        </div>
        <div class="pair"><button @click="tool('tuplet')">连音组</button><button @click="tool('harmony')">和声与歌词</button></div>
        <div v-if="chord && !multi" class="pair">
          <button @click="run(() => editor.deleteTone(state.note!.pitches.indexOf(tone!)))">移除 {{ pitchName(tone!) }}</button>
        </div>
      </template>
      <div v-else class="pair"><button @click="run(() => editor.setEntering(false))">结束录入</button></div>
    </div>
  </aside>
</template>
