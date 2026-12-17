<script setup lang="ts">
import { computed } from 'vue'
import { voiceGroups } from '../../voices/voiceGroups'
import type { NotaEditorInstance } from '../../api'
const props = defineProps<{ editor: NotaEditorInstance }>()
const emit = defineEmits<{ reset: [] }>()
const voices = computed(() => props.editor.state.lanes)
const groups = computed(() => voiceGroups(props.editor))
function choose(key: string) {
  props.editor.setLane(key)
  emit('reset')
}
</script>
<template>
  <div v-if="voices.length > 1" class="voices" role="group" aria-label="编辑声部">
    <button :aria-pressed="!editor.state.lane" @click="choose('')">全部声部</button>
    <div v-for="group in groups" :key="group.id" class="staff">
      <span v-if="group.label">{{ group.label }}</span>
      <button
        v-for="voice in group.buttons"
        :key="voice.key"
        :aria-pressed="editor.state.lane === voice.key"
        :aria-current="editor.state.currentLane === voice.key ? 'true' : undefined"
        :aria-label="'编辑声部 ' + voice.name"
        @click="choose(voice.key)"
      >{{ voice.text }}</button>
    </div>
  </div>
</template>
<style scoped>
.voices, .staff {
  display: flex;
  align-items: center;
  white-space: nowrap;
}
.voices {
  overflow-x: auto;
  scrollbar-width: thin;
  margin-bottom: 8px;
  border-bottom: 1px solid var(--nk-line);
  color: var(--nk-muted);
}
.staff::before {
  content: '';
  height: 14px;
  width: 1px;
  margin: 0 8px;
  background: var(--nk-line);
}
.staff span { font-size: 12px; padding: 0 6px }
.voices button {
  flex: none;
  position: relative;
  padding: 0 10px;
  font-size: 13px;
  outline-offset: -3px;
}
.voices button[aria-current=true] { color: var(--nk-text); font-weight: 600 }
.voices button[aria-pressed=true] {
  background: transparent;
  color: var(--nk-accent);
  font-weight: 600;
}
.voices button[aria-pressed=true]::after {
  content: '';
  position: absolute;
  inset: auto 8px 0;
  height: 2px;
  background: currentColor;
}
@media (hover: hover) {
  .voices button[aria-pressed=false]:hover {
    background: var(--nk-raised);
    color: var(--nk-text);
  }
}
@media (pointer: coarse) {
  .voices button { height: 44px }
}
</style>
