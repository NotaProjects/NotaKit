<script setup lang="ts">
import { computed } from 'vue'
import { Pause, Play, Repeat, Square, StepBack, Metronome, PanelBottomOpen, PanelBottomClose } from '@lucide/vue'
import { useStudio } from '../../composables/workspace'
import { shortcuts } from '@notakit/vue'

defineProps<{ panel?: boolean }>()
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
  <div class="transport" :class="{ panel }">
    <button :aria-label="(panel ? '底栏' : '') + (running ? '暂停' : '播放')" :title="playTitle + ' (空格)'" :aria-pressed="running" @click="toggle()">
      <Pause v-if="running" /><Play v-else />
    </button>
    <button :aria-label="panel ? '底栏停止' : '停止'" title="停止播放" :disabled="sound.status === 'stopped'" @click="run(player.stop)"><Square /></button>
    <button :aria-label="panel ? '底栏从头播放' : '从头播放'" :title="'从头播放 (' + shortcuts.shifted('空格') + ')'" @click="toggle(true)"><StepBack /></button>
    <button :aria-label="panel ? '底栏循环所选小节' : '循环所选小节'" title="循环所选小节" :aria-pressed="!!sound.loop" :disabled="!sound.loop && !state.position" @click="run(loop)"><Repeat /></button>
    <button :aria-label="panel ? '底栏节拍器' : '节拍器'" title="节拍器" :aria-pressed="metronome" @click="run(clickTrack)"><Metronome /></button>
    <button v-if="!panel" aria-label="播放设置" :title="bottom === 'playback' ? '收起播放台' : '展开播放台'"
      :aria-expanded="bottom === 'playback'" :aria-pressed="bottom === 'playback'" @click="dock('playback')">
      <PanelBottomClose v-if="bottom === 'playback'" /><PanelBottomOpen v-else />
    </button>
  </div>
</template>

<style scoped>
.transport { margin-left:auto; display:flex; gap:2px; padding-left:14px }
.transport.panel { margin: 0; padding: 0 }
.transport button:first-child { color:#8cceba }
.transport button:first-child svg { fill:currentColor }
</style>
