<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, shallowRef } from 'vue'
import type { NotaPlayer, PlayerState } from '@notakit/audio'
import { Pause, Play, RotateCcw, Undo2 } from '@lucide/vue'
import { NotaView, useNotaEditor, type Display } from '@notakit/vue'
import { jasmine as melody } from '../examples/jasmine'

const styles = { staff: '五线谱', jianpu: '简谱', mixed: '简五对照', single: '单线谱' } as const
const modes = Object.keys(styles) as Display[]
const mode = ref<Display>('staff')
const editor = useNotaEditor({ source: melody })
const playback = shallowRef<PlayerState>()
const opening = ref(false)
const failed = ref(false)
let player: NotaPlayer | undefined
let context: AudioContext | undefined

async function togglePlayback() {
  if (playback.value?.status === 'playing' || playback.value?.status === 'loading') {
    player?.pause()
    return
  }
  failed.value = false
  try {
    if (!player) {
      opening.value = true
      // 在点击回调中唤醒音频，避免等待动态模块后丢失浏览器的用户手势。
      context ??= new AudioContext()
      const [{ createPlayer }] = await Promise.all([import('@notakit/audio'), context.resume()])
      if (!context) return
      player = createPlayer({ context, onError: () => { failed.value = true } })
      player.bindEditor(editor)
      player.subscribe(state => { playback.value = state })
      opening.value = false
    }
    await player.play()
  } catch {
    opening.value = false
    failed.value = true
  }
}
onUnmounted(() => {
  player?.dispose()
  void context?.close()
  context = undefined
})

const stage = ref<HTMLElement>()
const narrow = matchMedia('(max-width: 640px)')
const width = ref(narrow.matches ? 215 : 520)
function resize() { width.value = narrow.matches ? 215 : 520 }
let timer: number
function stop() { clearInterval(timer) }
async function change(next: Display) {
  mode.value = next
  if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
    await nextTick()
    const delays = new Map<string, number>()
    for (const note of stage.value?.querySelectorAll<SVGElement>('.screen [data-note]:not(rect)') ?? []) {
      const id = note.dataset.note!
      if (!delays.has(id)) delays.set(id, Math.min(360, delays.size * 28))
      note.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 240, delay: delays.get(id), fill: 'backwards' })
    }
  }
}
onMounted(() => {
  narrow.addEventListener('change', resize)
  if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
    timer = window.setInterval(() => {
      if (stage.value!.getBoundingClientRect().bottom < 0 || document.hidden) return
      change(modes[(modes.indexOf(mode.value) + 1) % modes.length])
      if (mode.value === 'staff') stop()
    }, 4500)
  }
})
onUnmounted(() => { stop(); narrow.removeEventListener('change', resize) })
</script>

<template>
  <figure class="hero-score" @pointerdown="stop" @focusin="stop">
    <figcaption>
      <span>茉莉花</span>江苏民歌
      <button class="listen" :disabled="!editor.ready || opening" @click="togglePlayback">
        <template v-if="opening">加载中…</template>
        <template v-else-if="playback?.status === 'loading'"><Pause />取消</template>
        <template v-else-if="playback?.status === 'playing'"><Pause />暂停</template>
        <template v-else><Play />{{ playback?.status === 'paused' ? '继续' : '播放' }}</template>
      </button>
    </figcaption>
    <p v-if="failed" role="alert">播放失败，请重新点击播放。</p>
    <div class="stage" ref="stage">
      <NotaView :editor="editor" :mode="mode" :width="width" :playback="playback?.cursor" follow-playback />
    </div>
    <div class="score-controls">
      <div class="site-switch" role="group" aria-label="切换谱式">
        <button v-for="key in modes" :key="key" :aria-pressed="mode === key" @click="change(key)">{{ styles[key] }}</button>
      </div>
      <div class="tools">
        <span>{{ mode === 'single' ? '选中音符，按 [ 或 ] 改时值' : '选中音符，按 C D E 改音高' }}</span>
        <button aria-label="撤销" title="撤销" :disabled="!editor.canUndo" @click="editor.undo()"><Undo2 /></button>
        <button aria-label="还原旋律" title="还原旋律" :disabled="!editor.ready" @click="editor.load(melody)"><RotateCcw /></button>
      </div>
    </div>
  </figure>
</template>

<style scoped>
.listen {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-width: 78px;
  height: 34px;
  padding: 0 12px;
  border: 0;
  border-radius: 18px;
  color: var(--blue);
  background: #edf3ff;
  font: 500 14px system-ui, sans-serif;
  cursor: pointer;
}
.listen:hover:enabled { background: #dce9ff }
.listen:disabled { opacity: .6; cursor: wait }
.listen svg { width: 14px; height: 14px; fill: currentColor }
</style>
