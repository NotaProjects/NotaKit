<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { RotateCcw, X } from '@lucide/vue'
import { useNotaPanels, pitchName, type Signature, type NotaEditorInstance, type ToolPage } from '../api'
import { symbolGroups } from '../symbols/palette'
import { rangeInfo } from './selection'
import ToolControl from '../controls/ToolControl.vue'
import DynamicPanel from '../controls/panels/DynamicPanel.vue'
import MarkValue from '../controls/panels/MarkValue.vue'
import EventTools from '../controls/toolbar/EventTools.vue'
import StructureTools from '../controls/toolbar/StructureTools.vue'
import BlankMeasures from '../controls/panels/BlankMeasures.vue'
import MarkGrid from './MarkGrid.vue'
import PitchPanel from './PitchPanel.vue'
import { nameFields, readNames } from './names'
import { categories, choices, descriptions, fields, labels } from './catalog'

const props = defineProps<{ editor: NotaEditorInstance; category?: string; markName?: string; fixed?: boolean; hideTabs?: boolean }>()
const emit = defineEmits<{ close: []; switch: [page: ToolPage] }>()
const group = ref(props.category ?? '常用')
const choice = ref('')
const name = computed(() => choice.value.replace(/\*$/, ''))
const param = ref('')
const names = ref<string[]>([])
const optional = computed(() => nameFields(choice.value))
const destination = computed(() => ['segno','coda'].includes(choice.value))
const routes = computed(() => optional.value.map(label => props.editor.navigationTargets(label.startsWith('Segno') ? 'segno' : 'coda')))
const missing = computed(() => destination.value ? -1 : routes.value.findIndex(list => !list.length))
const numeric = computed(() => ['times', 'repeatBars', 'multiRest', 'space'].includes(name.value))
const passes = ref<number[]>([1])
const customPasses = ref(false)
const detail = ref(false)
const tied = ref('')
const picking = computed(() => choice.value.endsWith('*'))
const selection = computed(() => props.editor.state.selection)
const range = computed(() => (picking.value ? rangeInfo(props.editor, choice.value) : undefined))
const message = ref('')
const selected = computed(() => props.editor.state.selected)
const marks = computed(() => props.editor.getMarks())
const continuous = computed(() => props.editor.layoutOptions?.pagination === 'continuous')
const repeat = computed(() => props.editor.currentRepeat())
const entries = computed(() => marks.value.filter(m => m.name !== 'repeatBars' && !(continuous.value && m.name === 'pageBreak')))
function changeRepeat(action: 'expand' | 'remove') {
  message.value = props.editor.editRepeat(action) ? '' : props.editor.state.notice
}
// 源谱的换页在此处显示为换行，不能被普通换行覆盖。
const preserveBreak = computed(() => continuous.value && marks.value.some(m => m.name === 'pageBreak'))
watch([continuous, preserveBreak], () => {
  if ((continuous.value && name.value === 'pageBreak') || (preserveBreak.value && name.value === 'lineBreak')) choice.value = ''
})
watch([group, picking], ([category, active]) => emit('switch', { kind: 'marks', category, picking: active }))
const signature: Record<string, Signature> = { toKey: 'key', toTime: 'time', toClef: 'clef' }
const shortcuts = useNotaPanels(props.editor).tools
function used(key: string) {
  // 常用页也按记号的所属分类记录。
  const category = props.editor.state.symbols
    ? Object.keys(symbolGroups).find(tab => tab !== '常用' && symbolGroups[tab].includes(key))
    : Object.keys(categories).find(tab => key in categories[tab] || key + '*' in categories[tab])
  shortcuts.category(category ?? group.value)
}
watch(group, () => {
  detail.value = false
  choice.value = ''
  message.value = ''
})
function choose(key: string) {
  message.value = ''
  if (key === 'tuplet' || key === 'lyrics' || key === 'finger') {
    emit('switch', { kind: key })
    return
  }
  if (props.editor.state.symbols) {
    if (props.editor.writeSymbol(key)) used(key)
    emit('close')
    return
  }
  const existing = entries.value.find(m => m.name === key)
  if (existing && selection.value.count === 1 && !fields[key] && !key.endsWith('*') &&
    !['tempo', 'tie', 'finger'].includes(key) && !signature[key] && !nameFields(key).length) {
    apply(existing)
    return
  }
  if (key === 'tempo') {
    emit('switch', { kind: 'metronome' })
    return
  }
  if (key === 'blankBar' && !props.editor.state.note) {
    if (props.editor.setMark(key)) shortcuts.remember('blanks')
    return
  }
  if (signature[key]) {
    if (!props.editor.state.note) {
      message.value = '请先在谱面上选择起始音'
      return
    }
    emit('switch', { kind: signature[key], at: selected.value })
    return
  }
  choice.value = key
  if (!fields[key] && !nameFields(key).length && !key.endsWith('*') && key !== 'tie' && props.editor.state.note) apply()
}
watch(choice, () => {
  passes.value = [1]
  customPasses.value = false
  names.value = destination.value ? [] : routes.value.map(list => list[0]?.label ?? '')
  if (destination.value && routes.value[0]?.length) {
    const used = new Set(routes.value[0].map(r => r.label))
    let i = 1
    while (used.has(String(i))) i++
    names.value = [String(i)]
  }
  param.value = fields[name.value]?.[1] ?? ''
  message.value = ''
})
watch([selection, choice], () => {
  tied.value = ''
  message.value = ''
})

// 外部符号库可以直达参数表单。打开面板本身不会修改谱面。
if (props.markName && !props.editor.state.symbols && Object.hasOwn(categories[group.value] ?? {}, props.markName)
    && !signature[props.markName] && !['lyrics', 'finger', 'tempo'].includes(props.markName)) {
  choice.value = props.markName
}

function apply(entry?: (typeof entries.value)[number]) {
  try {
    if (!entry && range.value && !range.value.ready) return
    const key = name.value
    const arg = key === 'ending' && !customPasses.value ? passes.value.slice().sort((a,b) => a-b).join(',')
      : fields[key] ? String(param.value).trim() : ''
    const ids = entry ? [] : readNames(names.value, optional.value.length)
    if (!entry && fields[key] && !arg) throw Error('请填写' + fields[key][0])
    let args = arg ? [arg] : []
    if (['ending', 'figures', 'lyric'].includes(key)) args = arg.split(/[,，]/).map(s => s.trim())
    if (!picking.value && ids.length) args = ids
    if (key === 'tie' && tied.value) args = [tied.value]
    if (key === 'accidental' && !entry) {
      const note = props.editor.state.note
      const pitch = note?.pitches.find(p => p.id === props.editor.state.tone) ?? note?.pitches[0]
      if (!pitch) throw Error('请选择有音高的音符')
      args = [['bb', 'b', 'n', '#', '##'][pitch.alter + 2]]
    }
    if (key === 'space') args = [arg + 'mm']

    const changed = entry ? props.editor.removeMark(entry.index) : props.editor.setMark(key, args, picking.value)
    if (changed && !entry) used(choice.value)
    if (!entry) {
      choice.value = ''
      emit('close')
    }
    message.value = ''
  } catch (e) {
    message.value = (e as Error).message
  }
}
</script>

<template>
  <section class="nk-panel" aria-label="编辑记号">
    <MarkGrid v-if="!fixed || !markName" :applied="entries.map(e => e.name)" :detail="detail" :continuous="continuous" :preserve-break="preserveBreak" :fixed="fixed || hideTabs"
      v-model="group" :symbols="editor.state.symbols" :choice="choice" @choose="choose" @symbol-menu="editor.onSymbolContextMenu">
      <template #dynamics><DynamicPanel :editor="editor" @close="emit('close')" /></template>
      <BlankMeasures v-if="!detail && !editor.state.symbols && (group === '留空与标注' || group === '谱号与小节')"
        :editor="editor" @done="choice = ''; message = ''" />
      <EventTools v-if="!editor.state.symbols && !choice && ['奏法与装饰','节奏与连线','反复与跳转'].includes(group)" v-model:expanded="detail" :editor="editor" :group="group" />
      <StructureTools :key="group" v-model:expanded="detail" v-if="!editor.state.symbols && !choice && (group === '谱表与声部' || group === '留空与标注')"
        :editor="editor" :fixed="group === '留空与标注'" @chosen="emit('close')" />
      <div v-if="repeat && !choice && !detail && ['常用','反复与跳转'].includes(group)" class="applied">
        <button @click="changeRepeat('expand')">展开为音符</button>
        <button v-if="repeat.group" @click="changeRepeat('remove')">移除整组重复并保留空小节</button>
      </div>
      <details v-if="group === '反复与跳转' && !choice && !editor.state.symbols" class="order">
        <summary>演奏顺序</summary>{{ editor.state.orderError || editor.state.playOrder.join(' → ') }}
      </details>
      <PitchPanel v-if="group === '音符'" :editor="editor" />
      <div v-else-if="group === '已用' || (fixed && entries.length && !choice && !detail)" class="applied">
        <span v-if="!entries.length">当前选区没有已用记号</span>
        <button
          v-for="(entry, i) in entries"
          :key="i"
          @click="apply(entry)"
          :aria-label="entry.name === 'finger' ? '移除指法 ' + entry.args.join(' ') : '移除' + (labels[entry.name] ?? entry.name)"
        >
          {{ labels[entry.name] ?? entry.name }} {{ entry.args.join('、') }} <X />
        </button>
      </div>
    </MarkGrid>
    <div v-if="choice || message" class="nk-mark-controls">
      <div v-if="choice" class="form">
        <template v-for="(label, i) in optional" :key="label">
          <label v-if="destination">{{ label }}<input v-model="names[i]" placeholder="选填" @keydown.enter.prevent="apply()" /></label>
          <label v-else-if="routes[i].length">{{ label.split(' ')[0] }}
            <select v-model="names[i]">
              <option v-for="route in routes[i]" :value="route.label" :key="route.bar">第 {{ route.bar+1 }} 小节 {{ route.label }}</option>
            </select>
          </label>
          <span v-else>请先添加 {{ label.split(' ')[0] }} 记号</span>
        </template>
        <div v-if="fields[name]" class="form" role="group" :aria-label="fields[name][0]">{{ fields[name][0] }}
          <select v-if="choices[name]" :aria-label="fields[name][0]" v-model="param">
            <option v-for="v in choices[name]" :key="v" :value="v">{{ descriptions[v] ?? v }}</option>
          </select>
          <template v-else-if="name === 'ending'">
            <template v-if="!customPasses">
              <button v-for="n in 4" :key="n" :aria-pressed="passes.includes(n)" @click="passes = passes.includes(n) ? passes.filter(p => p !== n) : [...passes,n]">{{ n }}</button>
            </template>
            <input v-else v-model="param" placeholder="如 1,3,5" />
            <button @click="customPasses = !customPasses">{{ customPasses ? '常用' : '自定义' }}</button>
          </template>
          <template v-else-if="numeric">
            <button v-for="n in (name === 'space' ? [10,20,30] : [2,3,4,8])" :key="n" :aria-pressed="Number(param) === n" @click="param = String(n)">{{ n }}</button>
            <input type="number" :aria-label="fields[name][0]" :min="name === 'space' ? 0.01 : 2" :step="name === 'space' ? 'any' : 1" v-model="param" @keydown.enter.prevent="apply()" />
          </template>
          <MarkValue v-else :key="name" :kind="name" :label="fields[name][0]" v-model="param" @submit="apply()" />
        </div>
        <label v-if="name === 'tie' && (editor.state.note?.pitches.length ?? 0) > 1"
          >延续音
          <select v-model="tied">
            <option value="">整个和弦</option>
            <option v-for="(pitch, i) in editor.state.note?.pitches" :key="i" :value="String(i)">
              {{ pitchName(pitch) }}{{ pitch.tie ? '（取消）' : '' }}
            </option>
          </select>
        </label>
        <div v-if="range" class="range-info">
          <span role="status">{{ range.hint }}</span>
          <ToolControl v-if="editor.state.note" label="重新选取" @click="editor.select(-1)"><RotateCcw /></ToolControl>
        </div>
        <button
          v-if="editor.state.note"
          :disabled="missing >= 0 || (range && !range.ready) || (name === 'ending' && !customPasses && !passes.length)"
          class="apply"
          @click="apply()"
        >
          {{ name === 'copy' ? '在选段后复制' : '应用记号' }}
        </button>
        <span v-else-if="!range">请在谱面上选择起始音</span>
      </div>
      <p v-if="message" role="alert">{{ message }}</p>
    </div>
  </section>
</template>

<style src="./panel.css"></style>
