<script setup lang="ts">
import { useNotaPanels, type NotaEditorInstance } from '../../api'
import { computed } from 'vue'

const props = defineProps<{ editor: NotaEditorInstance; mark?: number }>()
const { remember } = useNotaPanels(props.editor).tools
const tones = computed(() => props.editor.getFingers(props.mark))
const current = computed(() => tones.value.find(t => t.id === props.editor.state.tone) ?? tones.value[0])
function setFinger(value?: number) {
  const tone = current.value
  if (!tone || (value === undefined && !tone.mark) || String(value) === tone.text) return
  const changed = props.editor.setFinger(value, tone.id, tone.mark)
  if (changed) remember('finger')
}
</script>

<template>
  <div class="nk-switch-head">
    <strong>指法</strong>
    <button v-if="current?.mark" class="clear" @click="setFinger()">清除指法</button>
  </div>
  <template v-if="current">
    <div class="tones" role="group" aria-label="指法对应音">
      <button v-for="t in tones" :key="t.id" :aria-label="'选择指法音 ' + t.name"
        :aria-pressed="t.id === current.id" @click="editor.select(editor.state.selected, false, t.id)">
        {{ t.name }}<small v-if="t.text">{{ t.text }}</small>
      </button>
    </div>
    <div class="fingers">
      <button v-for="n in [0,1,2,3,4,5]" :key="n" :aria-label="'指法 ' + n"
        :aria-pressed="current.text === String(n)" @click="setFinger(n)">{{ n }}</button>
    </div>
  </template>
  <p v-else>请在谱面上选择有音高的音符。</p>
</template>

<style scoped>
.clear { margin-left: auto }
.tones { display: flex; gap: 5px; flex-wrap: wrap; margin-bottom: 10px }
.tones button, .fingers button { background: var(--nk-surface); min-width: 0 }
.tones small { font-weight: 600; color: var(--nk-accent) }
.fingers { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 5px }
.fingers button { height: 44px; font: 600 19px NotaTinos, serif }
p { color: var(--nk-muted) }
</style>
