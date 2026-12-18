<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { Pause, Play, Square } from '@lucide/vue'
import { createPlayer } from '@notakit/audio'
import { buildPlaybackTimeline, type PlaybackPosition, type PlaybackTimeline, type PlaybackSession } from '@notakit/vue'
import { exportMIDI } from '@notakit/formats/midi'

const props = defineProps<{ editor?: PlaybackSession; source?: string }>()
const emit = defineEmits<{ cursor: [value: PlaybackPosition | null] }>()
const error = ref('')
const fail = (e: unknown) => { error.value = e instanceof Error ? e.message : String(e) }
const player = createPlayer({ onError: fail })
const state = shallowRef(player.state)
const timeline = shallowRef<PlaybackTimeline>()
const preview = ref(false)
const previewStatus = ref('')
let preparing = 0
const chord = ref(false)
const click = ref(false)
const volume = ref(0.8)
const rate = ref(1)
const from = ref(0)
const to = ref(0)
const duration = computed(() => timeline.value?.duration ?? 0)
const playing = computed(() => ['loading', 'playing'].includes(state.value.status))
const unsubscribe = player.subscribe(s => {
  if (s.cursor !== state.value.cursor) emit('cursor', s.cursor)
  state.value = s
})
onBeforeUnmount(() => {
  preparing++
  emit('cursor', null)
  unsubscribe()
  player.dispose()
})
watch([() => props.editor, () => props.source], ([editor, source], _, cleanup) => {
  let stale = false
  let refresh: ReturnType<typeof setTimeout> | undefined
  player.stop()
  function update(t: PlaybackTimeline) {
    timeline.value = t
    from.value = 0
    to.value = t.duration
    error.value = ''
  }
  function read() {
    try { update(player.timeline) } catch (e) { timeline.value = undefined; fail(e) }
  }
  timeline.value = undefined
  if (editor) {
    const detach = player.bindEditor(editor)
    const off = editor.onPlayback(event => {
      if (event.type !== 'change') return
      clearTimeout(refresh)
      refresh = setTimeout(read, 140)
    })
    cleanup(() => { clearTimeout(refresh); off(); detach() })
    read()
  } else if (source !== undefined) {
    cleanup(() => { stale = true })
    void buildPlaybackTimeline(source).then(t => {
      if (stale) return
      player.load(t)
      update(t)
    }).catch(e => { if (!stale) fail(e) })
  }
}, { immediate: true })

function play(selected = false) {
  error.value = ''
  void (selected ? player.playSelection() : player.play()).catch(fail)
}
function setPreview() {
  player.setPreview({ enabled: preview.value, chord: chord.value })
  const id = ++preparing
  previewStatus.value = ''
  if (!preview.value || !timeline.value) return
  previewStatus.value = '正在准备试听…'
  void player.prepare().then(() => {
    if (id === preparing) previewStatus.value = '试听已就绪'
  }).catch(e => {
    if (id !== preparing) return
    previewStatus.value = ''
    fail(e)
  })
}
function loop() {
  try {
    player.setLoop(state.value.loop ? null : { from: from.value, to: to.value })
    error.value = ''
  } catch (e) { fail(e) }
}
function midi() {
  try {
    const a = document.createElement('a')
    a.href = URL.createObjectURL(new Blob([new Uint8Array(exportMIDI(player.timeline))], { type: 'audio/midi' }))
    a.download = 'NotaKit.mid'
    a.click()
    setTimeout(() => URL.revokeObjectURL(a.href), 1000)
  } catch (e) { fail(e) }
}
const seconds = (v: number) => Math.floor(v / 60) + ':' + String(Math.floor(v % 60)).padStart(2, '0')
</script>

<template>
  <section aria-label="播放控制" class="playback">
    <div class="transport">
      <button class="start" :disabled="!duration" @click="playing ? player.pause() : play()">
        <Pause v-if="playing" /><Play v-else />{{ playing ? '暂停' : state.status === 'paused' ? '继续' : '播放' }}
      </button>
      <button aria-label="停止" @click="player.stop"><Square /></button>
      <button v-if="editor" :disabled="!duration" @click="play(true)">从选中处播放</button>
      <input class="progress" aria-label="播放位置" type="range" min="0" :max="duration" step="any" :disabled="!duration"
        :value="state.position" @input="player.seek(($event.target as HTMLInputElement).valueAsNumber)" />
      <output>{{ seconds(state.position) }} / {{ seconds(duration) }}</output>
      <select aria-label="速度倍率" v-model.number="rate" @change="player.setRate(rate)">
        <option v-for="r in [.5, .75, 1, 1.25, 1.5, 2]" :key="r" :value="r">{{ r }}×</option>
      </select>
      <label>音量<input aria-label="总音量" type="range" min="0" max="1" step=".01" v-model.number="volume" @input="player.setVolume(volume)" /></label>
    </div>
    <div>
      <label v-if="editor"><input type="checkbox" v-model="preview" @change="setPreview" />录入试听</label>
      <label v-if="editor && preview"><input type="checkbox" v-model="chord" @change="setPreview" />整个和弦</label>
      <label><input type="checkbox" v-model="click" @change="player.setMetronome(click)" />节拍器</label>
      <button :aria-pressed="!!state.loop" :disabled="!duration" @click="loop">{{ state.loop ? '取消循环' : '选段循环' }}</button>
      <button :disabled="!!state.loop" @click="from = state.position">起点 {{ from.toFixed(2) }} s</button>
      <button :disabled="!!state.loop" @click="to = state.position">终点 {{ to.toFixed(2) }} s</button>
      <button :disabled="!duration" @click="midi">导出 MIDI</button>
      <span v-if="state.status === 'loading'" role="status">正在加载音色…</span>
      <span v-else-if="state.cursor">第 {{ state.cursor.bar }} 小节 · 第 {{ state.cursor.occurrence }} 遍</span>
      <span v-else-if="previewStatus" role="status">{{ previewStatus }}</span>
    </div>
    <details v-if="timeline?.voices.length">
      <summary>声部混音</summary>
      <div v-for="(v, i) in timeline.voices" :key="v.id">
        <label>{{ v.name || '声部 ' + (i + 1) }}
          <input type="range" min="0" max="1" step=".01" value="1"
            @input="player.setVoice(v.id, { volume: ($event.target as HTMLInputElement).valueAsNumber })" />
        </label>
        <label><input type="checkbox" @change="player.setVoice(v.id, { mute: ($event.target as HTMLInputElement).checked })" />静音</label>
        <label><input type="checkbox" @change="player.setVoice(v.id, { solo: ($event.target as HTMLInputElement).checked })" />独奏</label>
      </div>
    </details>
    <details v-if="timeline?.warnings.length">
      <summary>演奏提示（{{ timeline.warnings.length }}）</summary>
      <p v-for="(warning, i) in timeline.warnings" :key="i">{{ warning }}</p>
    </details>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
</template>

<style scoped>
.playback { margin: 0 0 16px; padding: 14px; border: 1px solid var(--nk-line); border-radius: 10px; font-size: 14px;
  background: var(--nk-surface); font-variant-numeric: tabular-nums; accent-color: var(--blue); }
.playback div, label, button { display:flex; align-items:center; gap: 6px }
.playback div { flex-wrap: wrap; gap: 8px 12px }
.playback div + div, details { margin-top: 10px }
button, select { border-radius: 6px; border: 1px solid var(--nk-line); background: transparent; color: inherit; padding: 7px 10px; font: inherit }
button:enabled, select, summary, input { cursor:pointer }
button:disabled { opacity: .5 }
button:hover:enabled, summary { color: var(--blue) }
button.start, button.start:enabled:hover, [aria-pressed=true] { background: var(--blue); color:white; border-color:transparent }
svg { width:16px; height:16px }
input[type=range] { width: 90px }
input.progress { flex: 1 1 128px }
details div { margin: 8px 0 0 18px }
[role=alert] { color: var(--nk-danger) }
@media (max-width: 650px) { input.progress { order: 1; flex-basis: 100% } }
@media print { .playback { display: none } }
</style>
