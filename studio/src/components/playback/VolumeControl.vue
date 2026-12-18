<script setup lang="ts">
import { onScopeDispose, ref, useId } from 'vue'
import { Volume1, Volume2, VolumeX } from '@lucide/vue'
import { useStudio } from '../../composables/workspace'

const { playback: { volume, metronomeVolume } } = useStudio()
const id = useId()
const trigger = ref<HTMLButtonElement>()
const panel = ref<HTMLElement>()
const open = ref(false)
function position() {
  if (!open.value || !panel.value || !trigger.value) return
  const rect = trigger.value.getBoundingClientRect()
  const width = Math.min(308, innerWidth - 16)
  panel.value.style.left = Math.max(8, Math.min(rect.left + (rect.width - width) / 2, innerWidth - width - 8)) + 'px'
  panel.value.style.bottom = innerHeight - rect.top + 9 + 'px'
}
function toggle(event: Event) {
  open.value = (event as ToggleEvent).newState === 'open'
  if (open.value) position()
}
window.addEventListener('resize', position)
onScopeDispose(() => window.removeEventListener('resize', position))
</script>

<template>
  <button ref="trigger" :popovertarget="id" aria-label="音量设置" title="主音量与节拍器音量" :aria-expanded="open">
    <VolumeX v-if="!volume" /><Volume1 v-else-if="volume < 0.5" /><Volume2 v-else />
  </button>
  <div ref="panel" :id="id" class="volumes" popover="auto" role="group" aria-label="音量设置" @beforetoggle="toggle">
    <label>主音量<input type="range" min="0" max="1" step="0.05" v-model.number="volume" aria-label="主音量" />
      <span>{{ Math.round(volume * 100) }}%</span>
    </label>
    <label>节拍器<input type="range" min="0" max="1" step="0.05" v-model.number="metronomeVolume" aria-label="节拍器音量" />
      <span>{{ Math.round(metronomeVolume * 100) }}%</span>
    </label>
  </div>
</template>

<style scoped>
.volumes { width: min(308px, 100vw - 16px); padding: 10px 14px }
label { display: flex; align-items: center; gap: 12px }
label + label { margin-top: 4px }
input { flex: 1; padding: 0; margin: 0; height: 26px; accent-color: var(--accent); cursor: pointer }
span { min-width: 4ch; text-align: right; font-variant-numeric: tabular-nums; color: var(--muted) }
</style>
