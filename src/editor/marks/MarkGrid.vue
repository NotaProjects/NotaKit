<script setup lang="ts">
import { computed } from 'vue'
import NotaGlyph from './NotaGlyph.vue'
import { symbolGroups, symbolLabels } from '../symbols/palette'
import MarkTabs from './MarkTabs.vue'
import { categories, labels } from './catalog'
import { markMeanings } from './meanings'
import ToolControl from '../controls/ToolControl.vue'

const group=defineModel<string>({required:true})
const props=defineProps<{choice:string;symbols:boolean;fixed?:boolean;continuous?:boolean;preserveBreak?:boolean;applied:string[];detail?:boolean}>()
defineEmits<{choose:[name:string]; symbolMenu:[name:string, event:MouseEvent]}>()
const common=['tuplet','lyrics','fermata','staccato','cresc*','dim*','toKey','toTime','toClef','tempo','|:',':|']
const names = computed(() => {
  if (props.detail || group.value === '已用') return []
  if (props.symbols) return symbolGroups[group.value]
  const keys = group.value === '常用' ? common : Object.keys(categories[group.value] ?? {})
  return keys.filter(key => !(props.continuous && key === 'pageBreak') && !(props.preserveBreak && key === 'lineBreak'))
})
</script>

<template>
  <MarkTabs v-if="!fixed" :current="group" :count="applied.length" :symbols="symbols" @select="group = $event" />
  <div :key="group" class="nk-mark-scroll">
    <slot />
    <slot v-if="!detail && group==='力度'" name="dynamics" />
    <div v-else-if="names?.length" class="nk-mark-grid">
      <ToolControl visible-label v-for="name in names" :key="name"
        @contextmenu="$emit('symbolMenu',name,$event)"
        :label="symbols ? symbolLabels[name] : labels[name]" :hint="markMeanings[name]" :class="{ marked: applied.includes(name) }" :aria-pressed="choice===name || applied.includes(name)" @click="$emit('choose',name)">
        <NotaGlyph :name="name" />
        <span>{{ symbols ? symbolLabels[name] : labels[name] }}</span>
      </ToolControl>
    </div>
  </div>
</template>

<style>
.nk-mark-grid .marked { position:relative }
.nk-mark-grid .marked::after { content:'✓'; position:absolute; right:5px; top:3px; font:600 12px system-ui }
.nk-mark-grid { display:grid; grid-template-columns:repeat(6,minmax(0,1fr)); gap:5px }
.nk-mark-grid button { display:flex; flex-direction:column; gap:1px; min-height:42px; height:auto; background:var(--nk-surface); padding:2px; line-height:1.3; font-size:13px; overflow-wrap:anywhere }
.nk-editor .nk-mark-grid button svg.nk-lyrics-icon { fill:none; width:18px }
.nk-mark-grid button:has(svg) span { font-size:12px; color:var(--nk-muted) }
.nk-editor .nk-mark-grid button svg { width:46px; max-width:100%; height:26px; fill:currentColor; overflow:hidden }
@container (max-width:590px) {
  .nk-mark-grid { grid-template-columns:repeat(4,minmax(0,1fr)); }
}
</style>
