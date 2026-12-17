<script setup lang="ts">
import { Pause, Play, Repeat, Square, StepForward, Timer } from '@lucide/vue'
import { useStudio } from '../../composables/workspace'
import { shortcuts } from '@notakit/vue'

const { run, state, playback, dock, bottom } = useStudio()
const { running, toggle, player, state: sound, metronome, clickTrack, loop } = playback
</script>

<template>
  <div class="transport">
    <button :aria-label="running ? '暂停' : '播放'" title="播放或暂停 (空格)" :aria-pressed="running" @click="toggle()">
      <Pause v-if="running" /><Play v-else />
    </button>
    <button aria-label="停止" title="停止并回到开头" :disabled="sound.status === 'stopped'" @click="run(player.stop)"><Square /></button>
    <button aria-label="从选中处播放" :title="'从选中处播放 (' + shortcuts.shifted('空格') + ')'" :disabled="!state.position" @click="toggle(true)"><StepForward /></button>
    <button aria-label="循环所选小节" title="循环所选小节" :aria-pressed="!!sound.loop" :disabled="!sound.loop && !state.position" @click="run(loop)"><Repeat /></button>
    <button aria-label="节拍器" title="节拍器" :aria-pressed="metronome" @click="run(clickTrack)"><Timer /></button>
    <button aria-label="播放设置" title="速度、音量与光标" :aria-pressed="bottom === 'playback'" @click="dock('playback')">
      {{ sound.status === 'loading' ? '准备中…' : Math.round(sound.rate*100) + '%' }}
    </button>
  </div>
</template>

<style scoped>
.transport { margin-left:auto; display:flex; gap:2px; padding-left:14px }
.transport button:first-child { color:#8cceba }
.transport button:first-child svg { fill:currentColor }
</style>
