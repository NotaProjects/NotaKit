<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ChevronLeft, Plus, Trash2 } from '@lucide/vue'
import { useNotaPanels, type NotaEditorInstance } from '../../api'
import { clefNames } from '../../marks/catalog'
import InstrumentSelect from './InstrumentSelect.vue'
import SelectionTools from './SelectionTools.vue'
import FixedMark from '../panels/FixedMark.vue'

defineEmits<{ chosen: [] }>()
const props = defineProps<{ editor: NotaEditorInstance; fixed?: boolean }>()
const expanded = defineModel<boolean>('expanded', { default: false })
const state = computed(() => props.editor.state)
const panels = useNotaPanels(props.editor)
const levels = { voice: '声部', staff: '谱表', part: '分部' }
const actions = {
  instrument: '选择乐器', add: '新增', rename: '重命名', remove: '删除', attendance: '小节参与', move: '移入声部', copy: '复制到…',
  voice: '分出声部', staff: '分出谱表', group: '谱表组', cross: '跨谱表', fixed: '固定拍位记号',
}
type Action = keyof typeof actions
const action = ref<Action>()
const level = ref<keyof typeof levels>('voice')
const instrument = ref('')
const name = ref('')
const clef = ref('treble')
const brace = ref(true)
const selected = ref<number[]>([])
const destination = ref<number>()
const voice = ref<number>()
const bar = ref(0)
const rows = computed(() => props.editor.getStructure(bar.value))
const staves = computed(() => props.editor.getStaves())
const current = computed(() => rows.value.find(v => v.lane === (state.value.lane ?? state.value.position?.lane ?? state.value.currentLane)))
const targets = computed(() => rows.value.filter(v => action.value !== 'move' || v.voice !== current.value?.voice))
const target = computed(() => targets.value.find(v => v.voice === voice.value) ?? targets.value[0])
const splitting = computed(() => action.value === 'voice' || action.value === 'staff')
const needsNotes = computed(() => splitting.value || ['move','copy','cross'].includes(action.value ?? ''))
const error = ref('')
const confirm = ref(false)
const options = computed(() => staves.value.filter(s => !s.current || state.value.selection.count > 1))
const staffName = computed(() => action.value === 'staff' || (action.value === 'add' && level.value !== 'voice'))
const targetLevel = computed(() => {
  if (action.value === 'instrument' || action.value === 'remove' || action.value === 'rename') return level.value
  if (action.value === 'add') return level.value === 'voice' ? 'staff' : 'part'
  return 'voice'
})
const destinations = computed(() => {
  const key = targetLevel.value
  const seen = new Set<number>()
  return targets.value.filter(row => {
    if (seen.has(row[key])) return false
    seen.add(row[key])
    return true
  })
})
function targetName(v: typeof rows.value[number]) {
  if (targetLevel.value === 'part') return v.partLabel
  const staff = staves.value.find(s => s.id === v.staff)
  const label = staff ? staff.label + ' · ' + clefNames[staff.clef] : v.staffLabel
  if (targetLevel.value === 'staff') return label
  return staves.value.length === 1 ? v.voiceLabel : label + ' · ' + v.voiceLabel
}
const suggested = computed(() => {
  if (action.value === 'add' && level.value === 'part') {
    const parts = new Set(rows.value.map(v => v.partLabel))
    let i = parts.size + 1
    while (parts.has('分部' + i)) i++
    return '分部' + i
  }
  const names = staffName.value ? staves.value.map(s => s.label)
    : rows.value.filter(v => v.staff === (splitting.value ? current.value : target.value)?.staff).map(v => v.voiceLabel)
  const prefix = staffName.value ? '谱表' : '声部'
  let number = names.length + 1
  while (names.includes(prefix + number)) number++
  return prefix + number
})
const title = computed(() => action.value ? actions[action.value] + (['add','remove','rename'].includes(action.value) ? levels[level.value] : '') : '')
const blocked = computed(() => {
  if (needsNotes.value && !state.value.note) return '请在谱面上选择音符'
  if (needsNotes.value && action.value !== 'cross' && (!state.value.selection.contiguous || !state.value.sameLane)) return '请选择同一声部的连续音符'
  if ((splitting.value || action.value === 'move') && state.value.firstSelectedBar !== state.value.lastSelectedBar) return '请选择同一小节内的音符'
  if (action.value === 'group' && selected.value.length < 2) return '请至少选择两条谱表'
  if (action.value === 'cross' && !destination.value) return '请选择目标谱表'
  return ''
})
watch(needsNotes, (picking, _, cleanup) => { if (picking) cleanup(panels.pickRange()) })
watch([() => current.value?.voice, () => state.value.position?.bar], () => {
  if (action.value && !needsNotes.value) return
  voice.value = current.value?.voice
  bar.value = state.value.position?.bar ?? 0
}, { immediate: true })
watch([action, level, target, bar, () => state.value.selection], () => {
  confirm.value = false
  error.value = ''
})
watch(options, list => {
  if (!list.some(s => s.id === destination.value)) destination.value = list[0]?.id
}, { immediate: true })
function open(next?: Action) {
  expanded.value = !!next
  action.value = next
  name.value = ''
  selected.value = staves.value.length === 2 ? staves.value.map(s => s.id) : []
  clef.value = staves.value.length === 1 && staves.value[0].clef === 'treble' ? 'bass' : 'treble'
  const active = current.value
  voice.value = destinations.value.find(v => v[targetLevel.value] === active?.[targetLevel.value])?.voice
  bar.value = state.value.position?.bar ?? 0
  if (next === 'add' || splitting.value) name.value = suggested.value
}
watch([action, target, level], () => {
  if (action.value === 'instrument') instrument.value = (level.value === 'part' ? target.value?.partInstrument : target.value?.voiceInstrument) ?? ''
  if (action.value === 'rename') name.value = target.value?.names[level.value] ?? ''
})
watch(suggested, (next, prev) => { if (name.value === prev) name.value = next })
function apply() {
  const ed = props.editor
  const t = target.value
  const key = action.value
  if (!key || blocked.value || !t) return
  if (!confirm.value && (key === 'remove' || (key === 'attendance' && !t.absent))) {
    confirm.value = true
    return
  }
  const label = name.value.trim() || suggested.value
  try {
    const changed = key === 'add' ? ed.addStructure(level.value, t, label, clef.value)
      : key === 'instrument' && level.value !== 'staff' ? ed.setInstrument(level.value, t, instrument.value)
      : key === 'rename' ? ed.renameStructure(level.value, t, name.value.trim())
      : key === 'remove' ? ed.deleteStructure(level.value, t)
      : key === 'attendance' ? ed.setAbsent(bar.value, t.voice, !t.absent)
      : key === 'copy' ? ed.copyToMeasure(bar.value, t.voice)
      : key === 'move' ? ed.moveToVoice(t.voice)
      : key === 'cross' ? ed.displayOnStaff(destination.value!)
      : key === 'group' ? ed.groupStaves(selected.value, brace.value)
      : ed.setMark(key, [label, clef.value], true)
    if (changed) open()
    else error.value = ed.state.notice || '请检查选区和目标'
  } catch (e) { error.value = (e as Error).message }
}
</script>
<template>
  <section class="structure">
    <template v-if="!action">
      <button v-if="fixed" @click="open('fixed')">固定拍位记号</button>
      <template v-else>
        <SelectionTools :editor="editor" @reset="$emit('chosen')" />
        <div class="manage">
          <div class="levels">
            <button v-for="(label, key) in levels" :key="key" :aria-pressed="level === key" @click="level = key">{{ label }}</button>
          </div>
          <button class="add" @click="open('add')"><Plus />新增{{ levels[level] }}</button>
          <button v-if="level !== 'staff'" @click="open('instrument')">选择乐器</button>
          <button @click="open('rename')">重命名</button>
          <button class="remove" @click="open('remove')" :disabled="level !== 'voice' && new Set(rows.map(v => v[level])).size < 2">
            <Trash2 />删除{{ levels[level] }}
          </button>
        </div>
        <div class="operations">
          <button v-for="key in (['voice','staff','group','cross','move','copy','attendance'] as const)" :key="key"
            :disabled="(key === 'group' || key === 'cross') ? staves.length < 2 : key === 'move' ? rows.length < 2 : key === 'attendance' && !state.barCount"
            @click="open(key)">{{ actions[key] }}</button>
        </div>
        <small v-if="staves.length < 2">添加另一条谱表后可分组或跨谱表显示</small>
      </template>
    </template>
    <template v-else-if="target">
      <div class="heading">
        <button @click="open()"><ChevronLeft />返回</button><strong>{{ title }}</strong>
        <small v-if="needsNotes && state.selection.count">已选 {{ state.selection.count }} 音</small>
      </div>
      <div class="fields">
        <label v-if="action === 'instrument' || action === 'remove' || action === 'rename' || (destinations.length > 1 && ((action === 'add' && level !== 'part') || ['attendance','move','copy','fixed'].includes(action))) || action === 'move'">
          {{ action === 'add' ? '添加到' : '目标' }}
          <select :value="target.voice" :aria-label="'目标' + levels[targetLevel]" @change="voice = Number(($event.target as HTMLSelectElement).value)">
            <option v-for="v in destinations" :key="v.voice" :value="v.voice">{{ targetName(v) }}</option>
          </select>
        </label>
        <label v-if="['fixed','attendance','copy'].includes(action) && state.barCount > 1">小节
          <select aria-label="目标小节" v-model="bar"><option v-for="n in state.barCount" :key="n" :value="n-1">第 {{ n }} 小节</option></select>
        </label>
        <label v-if="action === 'instrument'">乐器
          <InstrumentSelect :value="instrument" :fallback="level === 'part' ? '播放器默认' : '跟随分部'" @choose="instrument = $event" />
        </label>
        <label v-if="action === 'rename'">名称<input v-model="name" :aria-label="levels[level] + '名称'" placeholder="自动命名" @keydown.enter.prevent="!$event.isComposing && apply()" /></label>
        <template v-if="action === 'add' || splitting">
          <label v-if="staffName">谱号<select v-model="clef"><option v-for="(label, id) in clefNames" :key="id" :value="id">{{ label }}</option></select></label>
          <label>名称<input v-model="name" :aria-label="action === 'add' ? '新' + levels[level] + '名' : staffName ? '新谱表名' : '新声部名'" :placeholder="suggested" @keydown.enter.prevent="!$event.isComposing && apply()" /></label>
        </template>
        <template v-if="action === 'group'">
          <label v-for="s in staves" :key="s.id"><input type="checkbox" v-model="selected" :value="s.id" />{{ s.label }} · {{ clefNames[s.clef] }}</label>
          <select v-model="brace" aria-label="括号类型"><option :value="true">大括号</option><option :value="false">直括号</option></select>
        </template>
        <label v-if="action === 'cross'">目标谱表<select v-model="destination">
          <option v-for="s in options" :key="s.id" :value="s.id">{{ s.label }} · {{ clefNames[s.clef] }}</option>
        </select></label>
        <FixedMark v-if="action === 'fixed'" :editor="editor" :bar="bar" :voice="target.voice" :absent="target.absent" @done="open()" />
        <template v-else>
          <span v-if="confirm" class="warn">{{ action === 'attendance' ? '将移除本声部在该小节的内容' : '将删除该' + levels[level] + '及其全部内容' }}</span>
          <small v-if="blocked">{{ blocked }}</small>
          <button v-if="confirm" @click="confirm = false">取消</button>
          <button :class="confirm ? 'danger' : 'apply'" :disabled="!!blocked" @click="apply">
            {{ confirm ? '确认移除' : action === 'attendance' ? target.absent ? '参与本小节' : '本小节缺席' : action === 'add' ? '创建' : action === 'remove' ? '删除' : '应用' }}
          </button>
        </template>
      </div>
      <span v-if="error" role="alert">{{ error }}</span>
    </template>
  </section>
</template>
<style scoped>
.structure { font-size:13px; padding-bottom:6px }
.manage,.levels,.fields,.heading { display:flex; align-items:center; flex-wrap:wrap; gap:6px }
.manage,.heading { margin-bottom:8px }
.levels { background:var(--nk-surface); padding:3px; border-radius:8px; gap:2px }
.structure .levels button { height:30px; padding:0 10px }
.structure button { font-size:13px; gap:4px }
.structure button svg { width:15px; height:15px; stroke:currentColor; fill:none }
.structure .add { color:var(--nk-accent); background:var(--nk-accent-soft) }
.operations { display:grid; grid-template-columns:repeat(auto-fit,minmax(90px,1fr)); gap:6px; margin-bottom:6px }
.operations button { background:var(--nk-surface); padding:0 4px }
.structure small { font-size:12px; color:var(--nk-muted) }
.fields label { flex-wrap:nowrap }
.fields select { max-width:min(260px,68cqw) }
.structure .danger { background:var(--nk-danger); color:white }
.warn { color:var(--nk-danger) }
@container (max-width:440px) {
  .manage { gap:3px }
  .manage button,.structure .levels button { padding:0 6px }
  .manage button svg { display:none }
  .operations { grid-template-columns:repeat(3,1fr) }
}
</style>
