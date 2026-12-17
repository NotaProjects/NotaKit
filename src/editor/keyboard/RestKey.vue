<script setup lang="ts">
import { computed } from 'vue'
import { allDurations, type NotaEditorInstance } from '../api'
import ToolControl from '../controls/ToolControl.vue'

const props = defineProps<{ editor: NotaEditorInstance; numeric: boolean }>()
const duration = computed(() => props.editor.state.duration)
const dotted = computed(() => props.editor.state.dotted)
// Bravura 的全休止符挂在线下，二分休止符坐在线上。
const symbols = {
  '128th': '\uE4EA', '64th': '\uE4E9', '32nd': '\uE4E8', '16th': '\uE4E7', eighth: '\uE4E6',
  quarter: '\uE4E5', half: '\uE4E4', whole: '\uE4E3',
}
const i = computed(() => allDurations.indexOf(duration.value))
const names = ['一百二十八分', '六十四分', '三十二分', '十六分', '八分', '四分', '二分', '全']
const name = computed(() => (dotted.value ? '附点' : '') + names[i.value] + '休止符')
</script>

<template>
  <ToolControl :label="name" :disabled="editor.state.chording" :hint="(editor.state.note && !editor.state.entering ? '改为' : '插入') + name"
    :shortcut="editor.state.symbols || editor.state.note || editor.state.entering ? '0' : 'N → 0'" @click="editor.writeRest()" >
    <span v-if="numeric">0</span>
    <svg v-else class="glyph" viewBox="0 0 30 36" aria-hidden="true">
      <g :transform="dotted ? 'translate(-3 0)' : undefined">
        <path v-if="i >= 6" d="M6 18H24" stroke="currentColor" />
        <text x="15" :y="[17, 14, 17, 14, 17, 18, 18, 18][i]" :font-size="[19, 22][i] ?? 25"
          text-anchor="middle">{{ symbols[duration] }}</text>
      </g>
      <circle v-if="dotted" cx="23" cy="17" r="1.6" />
    </svg>
  </ToolControl>
</template>
