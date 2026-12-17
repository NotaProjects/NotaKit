<script setup lang="ts">
import { useStudio } from '../../composables/workspace'
const { playback, run } = useStudio()
const { state, player, follow, chord, toggleChord, volume } = playback
function seconds(n: number) { return Math.floor(n / 60) + ':' + String(Math.floor(n % 60)).padStart(2,'0') }
function value(e: Event) { return Number((e.target as HTMLInputElement).value) }
</script>

<template>
  <div class="options">
    <label>速度<select aria-label="播放速度" :value="state.rate" @change="run(() => player.setRate(value($event)))">
      <option v-for="n in [0.5,0.75,0.85,1,1.15,1.25,1.5,2]" :key="n" :value="n">{{ Math.round(100*n) }}%</option>
    </select></label>
    <label>音量<input type="range" min="0" max="1" step="0.05" v-model.number="volume" @input="player.setVolume(value($event))" /></label>
    <label><input type="checkbox" v-model="follow" />光标跟随</label>
    <label><input type="checkbox" :checked="chord" @change="toggleChord" />试听整个和弦</label>
    <label v-if="state.duration" class="progress">
      {{ seconds(state.position) }}
      <input type="range" aria-label="播放位置" :value="state.position" min="0" :max="state.duration" step="0.01"
        @input="player.seek(value($event))" />
      {{ seconds(state.duration) }}
    </label>
  </div>
</template>

<style scoped>
.options, label { display:flex; align-items:center; gap:8px }
.options { flex-wrap:wrap; gap:18px; padding:4px 8px }
input { padding:0; margin:0; accent-color:var(--accent) }
.progress { flex:1; min-width:200px; font-variant-numeric:tabular-nums }
.progress input { flex:1 }
</style>
