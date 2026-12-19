<script setup lang="ts">
import { computed } from 'vue'
import { AudioLines, ScanLine } from '@lucide/vue'
import { useStudio } from '../../composables/workspace'
import ChordIcon from '../ChordIcon.vue'
import VolumeControl from './VolumeControl.vue'
import Transport from './Transport.vue'

defineEmits<{ export: []; sounds: [] }>()
const { playback, run } = useStudio()
const { state, player, follow, chord, toggleChord, countIn } = playback
// 打开播放台即可定位。没有可用时间轴时仍可修改设置。
const duration = computed(() => {
  try { return state.value.duration || player.timeline.duration }
  catch { return 0 }
})
function seconds(n: number) {
  const value = Math.floor(n / state.value.rate)
  return Math.floor(value / 60) + ':' + String(value % 60).padStart(2, '0')
}
function value(e: Event) { return Number((e.target as HTMLInputElement).value) }
</script>

<template>
  <div class="console" role="group" aria-label="播放台">
    <Transport panel />
    <div class="progress">
      <span>{{ state.status === 'loading' ? '准备中…' : seconds(state.position) }}</span>
      <input type="range" aria-label="播放位置" :disabled="!duration" :value="state.position" min="0" :max="duration" step="0.01"
        @input="player.seek(value($event))" />
      <span>{{ seconds(duration) }}</span>
    </div>
    <div class="options">
      <label>速度<select aria-label="播放速度" :value="state.rate" @change="run(() => player.setRate(value($event)))">
        <option v-for="n in [0.5,0.75,0.85,1,1.15,1.25,1.5,2]" :key="n" :value="n">{{ Math.round(100*n) }}%</option>
      </select></label>
      <label>预备拍<select v-model="countIn">
        <option :value="0">无</option><option :value="1">1 小节</option><option :value="2">2 小节</option>
      </select></label>
    </div>
    <div class="switches">
      <VolumeControl />
      <button aria-label="光标跟随" title="光标跟随" :aria-pressed="follow" @click="follow = !follow"><ScanLine /></button>
      <button aria-label="试听整个和弦" title="试听整个和弦" :aria-pressed="chord" @click="toggleChord">
        <ChordIcon preview />
      </button>
    </div>
    <button @click="$emit('sounds')">音源与混音</button>
    <button class="export" @click="$emit('export')"><AudioLines />导出音频</button>
  </div>
</template>

<style scoped>
.console, .options, .progress, .switches, label { display: flex; align-items: center; gap: 8px }
.console { flex-wrap: wrap; gap: 6px 16px; padding: 1px 2px }
.options { gap: 14px; color: var(--muted) }
.options select { color: var(--text) }
.progress { flex: 1; min-width: 182px; font-variant-numeric: tabular-nums; font-size: 13px; color: var(--muted) }
.progress input { flex: 1; padding: 0; margin: 0; accent-color: var(--accent); cursor: pointer }
.switches { gap: 3px }
.switches button { width: 32px; padding: 0 }
.switches .lucide-scan-line { transform: rotate(90deg) }
.switches button > .chord-icon { width: 23px; height: 24px }
.export { color: var(--accent); background: var(--control); padding: 0 10px }
@media (max-width: 930px) {
  .console { gap: 5px 12px }
  .progress { flex-basis: calc(100% - 200px) }
  .export { margin-left: auto }
}
@media (max-width: 500px) {
  .progress { order: 1; flex-basis: 100% }
}
</style>
