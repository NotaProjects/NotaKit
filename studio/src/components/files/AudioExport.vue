<script setup lang="ts">
import { computed, onScopeDispose, ref, watch } from 'vue'
import { Download, FolderOpen, Pause, Play } from '@lucide/vue'
import { voiceLevel, type MetronomeMode } from '@notakit/audio'
import { useStudio } from '../../composables/workspace'
import { download } from '../../services/files'
import { encodeAudio, fileStem, picker, writeTrack, type AudioFormat } from '../../services/recording'

const props = defineProps<{ format: AudioFormat }>()
const emit = defineEmits<{ busy: [boolean]; close: [] }>()
const { editor, state, playback, selectedBars, voices, title, notify } = useStudio()
const { player, state: sound, selectedBars: selection } = playback
const scope = ref(sound.value.loop ? 'loop' : selectedBars.value || state.selection.count > 1 ? 'selection' : 'all')
const bars = computed(() => {
  const range = selection.value
  if (!range) return ''
  return '第 ' + (range.first + 1) + (range.last === range.first ? '' : '–' + (range.last + 1)) + ' 小节'
})
const countIn = ref(playback.countIn.value)
const metronomeMode = ref<MetronomeMode>('meter')
const metronome = ref(playback.metronome.value)
const split = ref(false)
const previewId = ref<number>()
const tracks = computed(() => {
  const solo = [...playback.mix.values()].some(v => v.solo)
  return voices.value.map((v, index) => ({
    id: v.voice, name: String(index + 1).padStart(2, '0') + ' ' + (v.names.voice || v.names.staff || v.names.part || v.voiceLabel),
  })).filter(v => voiceLevel(playback.mix.get(v.id), solo) > 0)
})
watch(tracks, rows => {
  if (!rows.some(v => v.id === previewId.value)) previewId.value = rows[0]?.id
}, { immediate: true })
const status = ref('')
const error = ref('')
const zip = ref(!picker.showDirectoryPicker)
const directory = computed(() => split.value && !zip.value)
const audio = ref<HTMLAudioElement>()
const playing = ref(false)
const position = ref(0)
const length = ref(0)
const cache = new Map<number | undefined, Blob>()
let job: AbortController | undefined
let url = ''
function resetPreview() {
  audio.value?.pause()
  audio.value?.removeAttribute('src')
  if (url) URL.revokeObjectURL(url)
  url = ''
  playing.value = false
  position.value = length.value = 0
}
function invalidate() {
  job?.abort()
  resetPreview()
  cache.clear()
  error.value = ''
}
const off = editor.onPlayback(event => {
  if (event.type !== 'preview') invalidate()
})
onScopeDispose(() => { off(); invalidate() })
watch([previewId, split], resetPreview)
watch([playback.countIn, playback.metronome], ([intro, click], [oldIntro, oldClick]) => {
  if (intro !== oldIntro) countIn.value = intro
  if (click !== oldClick) metronome.value = click
})
watch([scope, bars, countIn, metronome, () => props.format, () => sound.value.rate, () => sound.value.loop,
  playback.volume, playback.metronomeVolume, metronomeMode, playback.mix, playback.sounds.choices], () => {
  if ((scope.value === 'selection' && !bars.value) || (scope.value === 'loop' && !sound.value.loop)) scope.value = 'all'
  invalidate()
})
watch(playback.running, running => { if (running) audio.value?.pause() })

async function recording(signal: AbortSignal, voice?: number) {
  const cached = cache.get(voice)
  if (cached) return cached
  const range = scope.value === 'selection' ? playback.barRange(selection.value!) :
    scope.value === 'loop' ? sound.value.loop! : undefined
  const buffer = await player.render({ range, voice, countIn: countIn.value, metronome: metronome.value,
    metronomeMode: metronomeMode.value, signal })
  const hasClap = player.timeline.notes.some(n => n.percussion && !playback.sounds.choices.has(n.voice) && (voice === undefined || n.voice === voice)
    && (!range || (n.start >= range.from && n.start < range.to)))
  const hasClick = !playback.sounds.choices.has(0) && (metronome.value || countIn.value > 0)
  const blob = await encodeAudio(buffer, props.format, signal, hasClap || hasClick)
  signal.throwIfAborted()
  cache.set(voice, blob)
  return blob
}

async function run(action: (signal: AbortSignal) => Promise<void>) {
  if (job) return
  job = new AbortController()
  const { signal } = job
  status.value = '正在生成音频…'
  error.value = ''
  emit('busy', true)
  try {
    await action(signal)
  } catch (e) {
    if (signal.aborted || (e instanceof DOMException && e.name === 'AbortError')) return
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    status.value = ''
    job = undefined
    emit('busy', false)
  }
}

function preview() {
  if (playing.value) return audio.value?.pause()
  void run(async signal => {
    if (playback.running.value) player.pause()
    const element = audio.value!
    if (!url) {
      const blob = await recording(signal, split.value ? previewId.value : undefined)
      signal.throwIfAborted()
      element.src = url = URL.createObjectURL(blob)
    }
    await element.play()
  })
}
function time(seconds: number) {
  return Math.floor(seconds / 60) + ':' + String(Math.floor(seconds % 60)).padStart(2, '0')
}
async function save(signal: AbortSignal) {
  audio.value?.pause()
  const stem = fileStem(title.value) + (scope.value === 'selection' ? '-' + bars.value.replaceAll(' ', '') :
    scope.value === 'loop' ? '-循环段' : '')
  if (!split.value) {
    const blob = await recording(signal)
    signal.throwIfAborted()
    download(stem + '.' + props.format, blob)
    emit('close')
    return
  }
  let folder: FileSystemDirectoryHandle | undefined
  let saved = 0
  try {
    if (directory.value) {
      status.value = '正在选择文件夹…'
      folder = await picker.showDirectoryPicker!({ mode: 'readwrite', id: 'nota-studio-tracks' })
    }
    const entries: Record<string, Uint8Array> = {}
    const rows = tracks.value
    for (const track of rows) {
      signal.throwIfAborted()
      status.value = '正在导出 ' + (saved + 1) + ' / ' + rows.length
      const name = stem + '-' + fileStem(track.name)
      const blob = await recording(signal, track.id)
      if (folder) await writeTrack(folder, name, props.format, blob, signal)
      else entries[name + '.' + props.format] = new Uint8Array(await blob.arrayBuffer())
      saved++
    }
    if (folder) notify('已将 ' + saved + ' 个声部保存到「' + folder.name + '」')
    else {
      const { zipSync } = await import('fflate')
      signal.throwIfAborted()
      download(stem + '-分声部.zip', zipSync(entries, { level: 0 }))
    }
    emit('close')
  } catch (e) {
    if (directory.value && e instanceof DOMException && ['NotAllowedError', 'SecurityError'].includes(e.name)) {
      zip.value = true
      throw Error('无法写入文件夹，可改用 ZIP 下载。' + (saved ? '已写入 ' + saved + ' 个声部。' : ''))
    }
    throw e
  }
}
</script>

<template>
  <label>导出范围
    <select v-model="scope" :disabled="!!status">
      <option value="all">全曲</option>
      <option v-if="bars" value="selection">所选小节 · {{ bars }}</option>
      <option v-if="sound.loop" value="loop">循环段（一次）</option>
    </select>
  </label>
  <label>声部方式
    <select v-model="split" :disabled="!!status">
      <option :value="false">当前混音</option>
      <option :value="true">分声部导出（{{ tracks.length }} 个文件）</option>
    </select>
  </label>
  <label v-if="split && tracks.length">试听声部
    <select v-model="previewId" :disabled="!!status">
      <option v-for="v in tracks" :key="v.id" :value="v.id">{{ v.name }}</option>
    </select>
  </label>
  <label>预备拍
    <select v-model="countIn" :disabled="!!status">
      <option :value="0">无</option><option :value="1">1 小节</option><option :value="2">2 小节</option>
    </select>
  </label>
  <label>节拍强弱
    <select v-model="metronomeMode" :disabled="!!status || (!countIn && !metronome)">
      <option value="meter">按拍号</option><option value="strong">全强</option><option value="weak">全弱</option>
    </select>
  </label>
  <div class="click">
    <label><input v-model="metronome" type="checkbox" :disabled="!!status" />全程节拍器</label>
    <small>速度 {{ Math.round(sound.rate * 100) }}% · {{ tracks.length }} / {{ voices.length }} 声部</small>
  </div>
  <audio ref="audio" @play="playing = true" @pause="playing = false"
    @loadedmetadata="length = audio!.duration" @timeupdate="position = audio!.currentTime" />
  <div v-if="length" class="progress">
    {{ time(position) }}
    <input type="range" aria-label="试听位置" min="0" :max="length" step="0.01" :value="position"
      @input="audio!.currentTime = Number(($event.target as HTMLInputElement).value)" />
    {{ time(length) }}
  </div>
  <small v-if="status" role="status">{{ status }}</small>
  <div v-else-if="error" role="alert">{{ error }}</div>
  <small v-else-if="!tracks.length">没有可听声部，请检查静音和独奏设置。</small>
  <footer>
    <button class="listen" :disabled="!!status || !tracks.length" @click="preview">
      <Pause v-if="playing" /><Play v-else />{{ playing ? '暂停试听' : '试听' }}
    </button>
    <button @click="emit('close')">取消</button>
    <button class="primary" :disabled="!!status || !tracks.length" @click="run(save)">
      <FolderOpen v-if="directory" /><Download v-else />{{ directory ? '选择文件夹…' : split ? '下载 ZIP' : '下载' }}
    </button>
  </footer>
</template>

<style scoped>
label, .click, .progress { display: flex; gap: 10px; align-items: center }
label > select { margin-left: auto; width: calc(100% - 66px) }
.progress input { flex: 1 }
.click { justify-content: space-between }
input { accent-color: var(--accent); height: 16px; margin: 0; padding: 0 }
input[type=checkbox] { width: 16px }
.listen { margin-right: auto; color: var(--accent) }
.progress { font-size: 13px; font-variant-numeric: tabular-nums }
[role=alert] { color: #ffac9a }
</style>
