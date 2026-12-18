<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import DurationGlyph from '../glyphs/DurationGlyph.vue'
import { allDurations, unitOf, type NotaEditorInstance } from '../../api'

const props = defineProps<{ editor: NotaEditorInstance; group: string }>()
const state = computed(() => props.editor.state)
const canHideRest = computed(() => {
  const note = state.value.note
  return note && !note.hidden && !note.pitches.length && (!note.kind || note.kind === 'barRest')
})
const expanded = defineModel<boolean>('expanded', { default: false })
const step = ref('D')
const durations = [...allDurations].reverse().slice(2)
const signs = ['重降','降','还原','升','重升']
const glyphs = ['♭♭','♭','♮','♯','♯♯']
function showGrace() {
  const pitch = state.value.note?.pitches.find(p => p.id === state.value.tone) ?? state.value.note?.pitches[0]
  if (!pitch) return
  octave.value = pitch.octave
  step.value = pitch.step
  alter.value = pitch.alter
  expanded.value = true
}
function insert() {
  if (props.editor.insertGrace(step.value, octave.value, alter.value, unit.value, after.value)) expanded.value = false
  else error.value = state.value.notice
}
const alter = ref(0)
const octave = ref(4)
const unit = ref(8)
const after = ref(false)
const error = ref('')
const start = computed(() => state.value.firstSelectedBar)
const end = computed(() => state.value.lastSelectedBar)
const pending = ref<'MultiRest' | 'RepeatBars'>()
watch([() => state.value.selection, () => props.group], () => {
  expanded.value = false
  pending.value = undefined
  error.value = ''
})
function run(action: () => boolean) {
  error.value = action() ? '' : state.value.notice || '请检查选区'
  pending.value = undefined
}
</script>
<template>
  <template v-if="group === '奏法与装饰' && state.capabilities?.insertGrace === null">
    <button v-if="!expanded" class="grace-open" @click="showGrace">插入倚音…</button>
    <section v-else class="grace-keys">
      <div class="row">
        <button :aria-pressed="!after" @click="after = false">前倚音</button>
        <button :aria-pressed="after" @click="after = true">后倚音</button>
        <button class="cancel" @click="expanded = false">取消</button>
        <button class="apply" @click="insert">插入 {{ step }}{{ alter ? glyphs[alter+2] : '' }}{{ octave }}</button>
      </div>
      <div class="row">
        <div class="keys">
          <button v-for="s in 'CDEFGAB'" :key="s" :aria-pressed="s === step" @click="step = s">{{ s }}</button>
        </div>
        <div class="keys">
          <button :disabled="octave <= 0" aria-label="降低八度" @click="octave--">−</button>
          <span>八度 {{ octave }}</span>
          <button :disabled="octave >= 8" aria-label="升高八度" @click="octave++">+</button>
        </div>
      </div>
      <div class="row">
        <div class="keys">
          <button v-for="(sign,i) in signs" :key="sign" :aria-label="sign" :aria-pressed="alter === i-2" @click="alter = i-2">{{ glyphs[i] }}</button>
        </div>
        <div class="keys">
          <button v-for="d in durations" :key="d" :aria-label="'倚音时值 1/' + unitOf(d)" :aria-pressed="unit === unitOf(d)" @click="unit = unitOf(d)">
            <DurationGlyph :value="d" />
          </button>
        </div>
      </div>
    </section>
  </template>
  <div v-if="group === '节奏与连线' && (canHideRest || editor.hiddenRests().length)" class="extras">
    <button v-if="canHideRest"
      @click="run(() => editor.setRestHidden(state.selected, true))">隐藏休止</button>
    <button v-for="rest in editor.hiddenRests()" :key="rest.index" @click="run(() => editor.setRestHidden(rest.index, false))">
      恢复第 {{ rest.bar+1 }} 小节休止 {{ rest.lane.split('/').filter(Boolean).join(' · ') }}（第 {{ rest.index+1 }} 个事件）
    </button>
  </div>
  <div v-if="group === '反复与跳转' && start !== undefined && end !== undefined && state.capabilities && 'Ok' in state.capabilities.groupBars" class="extras">
    <template v-if="pending">
      替换本声部第 {{ start+1 }} 至 {{ end+1 }} 小节的全部内容？
      <button @click="run(() => editor.groupMeasures(pending!))">确认替换</button>
      <button @click="pending = undefined">取消</button>
    </template>
    <template v-else>
      <button @click="pending = 'RepeatBars'">选区改为多小节重复</button>
      <button @click="pending = 'MultiRest'">选区改为多小节休止</button>
    </template>
  </div>
  <span v-if="error" role="alert">{{ error }}</span>
</template>
<style scoped>
.grace-open { margin-bottom:6px; color:var(--nk-accent); background:var(--nk-accent-soft) }
.grace-keys { display:grid; gap:6px; max-width:620px; margin:auto }
.row,.keys { display:flex; align-items:center; gap:4px }
.row { flex-wrap:wrap; column-gap:10px }
.keys { flex:1 1 auto }
.keys button { flex:1; padding:0; background:var(--nk-surface); font-size:16px; min-width:32px }
.keys span { font-size:13px }
.grace-keys button { height:36px }
.grace-keys .cancel { margin-left:auto }
.grace-keys button :deep(svg) { width:30px; height:32px; font-family:Bravura; fill:currentColor }
@container (max-width:500px) {
  .row { column-gap:4px }
  .row > button { padding:0 7px; font-size:13px }
  .keys { flex-basis:100% }
}

.extras:not(:empty) { margin-bottom:8px; font-size:13px }
</style>
