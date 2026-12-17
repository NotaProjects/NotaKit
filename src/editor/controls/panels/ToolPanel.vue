<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import PanelPin from '../host/PanelPin.vue'
import { ChevronLeft } from '@lucide/vue'
import { useNotaPanels, markGroups, type EditorMode, type NotaEditorInstance, type ToolPage } from '../../api'
import LyricFields from './LyricFields.vue'
import EditorHelp from '../../EditorHelp.vue'
import ScoreSettings from '../settings/ScoreSettings.vue'
import MarkPanel from '../../marks/MarkPanel.vue'
import ToolControl from '../ToolControl.vue'
import TupletPanel from './TupletPanel.vue'
import AnnotationPanel from './AnnotationPanel.vue'
import BarlinePanel from './BarlinePanel.vue'
import MarkTabs from '../../marks/MarkTabs.vue'
import FingerPanel from './FingerPanel.vue'
import TempoPanel from './TempoPanel.vue'

const props = defineProps<{
  page: ToolPage; editor: NotaEditorInstance; expanded: boolean; numeric: boolean; standalone?: boolean
  hideModes?: boolean; floating?: boolean; pinnable?: boolean
}>()
const pinned = defineModel<boolean>('pinned', { default: false })
const modes: Record<EditorMode, string> = { staff: '五线谱', jianpu: '简谱', mixed: '简五对照', single: '单线谱', symbols: '无谱线' }
watch(() => !!props.page.picking || props.page.kind === 'tuplet', (active, _, cleanup) => {
  if (active) cleanup(useNotaPanels(props.editor).pickRange())
}, { immediate: true })
const categories: Partial<Record<ToolPage['kind'], string>> = {
  lyrics: markGroups.harmony, tuplet: markGroups.rhythm, finger: markGroups.playing, metronome: markGroups.tempo,
}
const current = computed(() => categories[props.page.kind])
defineEmits<{close:[];back:[];switch:[page:ToolPage]}>()
const panel=ref<HTMLElement>()
onMounted(()=>{
  if (props.standalone || props.floating) return
  const el=panel.value!
  if (!el.contains(document.activeElement)) el.focus({preventScroll:true})
  const box=el.getBoundingClientRect()
  if(box.top<0||box.bottom>innerHeight) el.scrollIntoView({block:'nearest'})
})
</script>
<template>
  <section ref="panel" tabindex="-1" aria-label="操作栏" class="nk-switch"
    :class="{ standalone, 'can-pin': pinnable, 'has-title': floating, 'at-bottom': expanded,
      'with-tabs': page.kind === 'marks' || page.kind === 'help' }">
    <div class="nk-switch-inner">
      <ToolControl v-if="!standalone && !floating" label="返回录入" shortcut="Esc" class="nk-back" @click="$emit('back')"><ChevronLeft/></ToolControl>
      <PanelPin v-if="pinnable" v-model="pinned" />
      <MarkTabs v-if="current && !standalone && !page.singleCategory" :current="current"
        @select="$emit('switch', {kind: 'marks', category: $event})" />
      <MarkPanel v-if="page.kind==='marks'" :category="page.category" :mark-name="page.markName" :fixed="standalone && !!page.category"
        :hide-tabs="page.singleCategory" :editor="editor" @switch="$emit('switch',{ ...$event, singleCategory: page.singleCategory })" @close="$emit('close')" />
      <AnnotationPanel v-else-if="page.kind==='annotation' && page.mark" :editor="editor" :mark="page.mark" @close="$emit('close')" />
      <FingerPanel v-else-if="page.kind==='finger'" :editor="editor" :mark="page.mark" />
      <TempoPanel v-else-if="page.kind==='metronome'" :editor="editor" :mark="page.mark" @close="$emit('close')" />
      <BarlinePanel v-else-if="page.kind==='barline' && page.at!==undefined" :editor="editor" :bar="page.bar!" :at="page.at" :before="page.before" @close="$emit('close')" />
      <TupletPanel v-else-if="page.kind==='tuplet'" :editor="editor" @close="$emit('close')" />
      <LyricFields v-else-if="page.kind==='lyrics'" :editor="editor" />
      <EditorHelp :symbols="editor.state.symbols" :single="editor.state.single" v-else-if="page.kind==='help'" :expanded="expanded" :numeric="numeric" :mixed="editor.mode==='mixed'" />
      <ScoreSettings v-else :fixed="standalone" :editor="editor" :page="page" @close="$emit('close')">
        <div v-if="!hideModes" class="nk-modes" role="group" aria-label="谱式">
          <button v-for="(label, key) in modes" :key="key" :aria-pressed="editor.mode === key" type="button"
            @click="editor.setMode(key)">{{ label }}</button>
        </div>
      </ScoreSettings>
    </div>
  </section>
</template>
<style>
.nk-switch {
  container-type:inline-size; background:var(--nk-raised); outline:none;
  border-bottom:1px solid var(--nk-line);
}
.nk-switch.standalone { border:none; border-radius:8px }
.nk-switch:is(.standalone, .has-title) .nk-switch-head { padding-left:0 }
.nk-switch:is(.standalone, .has-title) .categories { margin-left:0 }
.nk-switch.can-pin .nk-pin { position:absolute; left:46px; top:8px; width:36px; padding:0 }
.nk-switch.can-pin .categories { margin-left:76px }
.nk-switch.can-pin:not(:has(.categories)) .nk-switch-head { padding-left:76px }
.nk-switch.at-bottom {
  order:1; position:sticky; bottom:0; z-index:1; border-bottom:none; border-top:1px solid var(--nk-line);
  min-height:216px; max-height:min(54dvh,400px); overflow:auto;
}
.nk-switch-inner { max-width:650px; margin:auto; padding:8px 12px 12px; position:relative }
.nk-switch.at-bottom:has(.verses) { min-height:0 }
.nk-switch.with-tabs { height:min(216px,54dvh); min-height:0; overflow:hidden }
.with-tabs .nk-switch-inner { max-width:900px; height:100%; padding-bottom:8px }
.nk-switch.standalone.with-tabs:has(.nk-dynamics) { height:auto }
.nk-switch.standalone.with-tabs:has(.nk-dynamics) .nk-mark-scroll { flex:auto }
.nk-switch .nk-back { position:absolute; top:8px; left:8px; width:36px; height:36px; border-radius:6px; color:var(--nk-muted) }
.nk-editor .nk-switch .nk-back svg { width:21px; height:21px }
.nk-switch-head { min-height:36px; display:flex; align-items:center; gap:4px; margin-bottom:8px; padding-left:38px }
.nk-switch-inner > .categories + .nk-switch-head { padding-left:0 }
.nk-switch-head small { margin-left:auto; color:var(--nk-muted); white-space:nowrap }
.nk-switch-head strong { font-size:15px; font-weight:600 }
.nk-switch .nk-switch-head button { padding:0 9px; height:34px }
.nk-switch button[aria-pressed="true"] { color:var(--nk-accent); background:var(--nk-accent-soft); font-weight:600 }
@container (max-width:390px) {
  .nk-switch-inner { padding-inline:8px }
  .nk-switch .nk-switch-head button { padding:0 5px; font-size:13px }
}
@media print { .nk-switch {display:none} }
</style>
