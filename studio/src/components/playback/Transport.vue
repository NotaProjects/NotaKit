<script setup lang="ts">
import { computed } from 'vue'
import { Pause, Play, Repeat, Square, StepBack, Metronome } from '@lucide/vue'
import { useStudio } from '../../composables/workspace'
import { shortcuts } from '@notakit/vue'

const { run, state, playback, dock, bottom } = useStudio()
const { running, toggle, player, state: sound, metronome, clickTrack, loop } = playback
const playTitle = computed(() => {
  if (running.value) return '暂停'
  if (sound.value.status === 'paused') return '继续播放'
  if (sound.value.loop) return '播放循环'
  return state.position ? '从选中处播放' : '从头播放'
})
</script>

<template>
  <div class="transport">
    <button :aria-label="running ? '暂停' : '播放'" :title="playTitle + ' (空格)'" :aria-pressed="running" @click="toggle()">
      <Pause v-if="running" /><Play v-else />
    </button>
    <button aria-label="停止" title="停止播放" :disabled="sound.status === 'stopped'" @click="run(player.stop)"><Square /></button>
    <button aria-label="从头播放" :title="'从头播放 (' + shortcuts.shifted('空格') + ')'" @click="toggle(true)"><StepBack /></button>
    <button aria-label="循环所选小节" title="循环所选小节" :aria-pressed="!!sound.loop" :disabled="!sound.loop && !state.position" @click="run(loop)"><Repeat /></button>
    <button aria-label="节拍器" title="节拍器" :aria-pressed="metronome" @click="run(clickTrack)"><Metronome /></button>
    <button aria-label="播放设置" title="播放倍率、音量与光标，不改变谱面速度" :aria-pressed="bottom === 'playback'" @click="dock('playback')">
      {{ sound.status === 'loading' ? '准备中…' : Math.round(sound.rate*100) + '%' }}
    </button>
  </div>
</template>

<style scoped>
.transport { margin-left:auto; display:flex; gap:2px; padding-left:14px }
.transport button:first-child { color:#8cceba }
.transport button:first-child svg { fill:currentColor }
</style>
