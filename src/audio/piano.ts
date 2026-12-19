import { clap, pcmSample } from './percussion.js'
import type { PlaybackTone } from '../engine/performance.js'

export interface InstrumentTone extends PlaybackTone {
  voice?: number
  velocity?: number
}

export interface SoundRequest extends PlaybackTone {
  voice: number
  velocity: number
  /** Web Audio 时钟下的绝对时间，单位秒。 */
  when: number
  duration: number
  offset: number
}

/** 同一音源可由多个声部共用。返回尚未调度的节点，由播放器统一控制启停。 */
export interface Instrument {
  /** 音源已自行应用力度、包络和延音，播放器仅在音符边界淡出。 */
  readonly shaped?: boolean
  prepare(context: BaseAudioContext, tones: readonly InstrumentTone[]): Promise<void>
  create(context: BaseAudioContext, sound: SoundRequest): AudioScheduledSourceNode
  dispose?(): void
}

const sampleKey = (pitch: number) => Math.min(108, Math.max(21, pitch))
const loopStart = (b: AudioBuffer) => Math.floor(b.length * 0.29)
const loopEnd = (b: AudioBuffer) => Math.floor(b.length * 0.51)

// FluidR3 的原始峰值约 -21 dBFS。只处理解码副本，长音用交叉淡化过的尾部续响。
function prepareTail(buffer: AudioBuffer) {
  const end = loopEnd(buffer)
  const start = loopStart(buffer)
  const overlap = Math.floor(buffer.length * 0.07)
  for (let c = 0; c < buffer.numberOfChannels; c++) {
    const data = buffer.getChannelData(c)
    for (let i = 0; i < data.length; i++) data[i] *= 7
    for (let i = 0; i < overlap; i++) {
      const t = i / overlap
      data[end - overlap + i] = data[end - overlap + i] * (1 - t) + data[start - overlap + i] * t
    }
  }
}

/** 原始 MIDI.js 音色仅作为数据读取，不执行下载的脚本。88 键按 A0 至 C8 排列。 */
export function fluidPiano(url?: string | URL): Instrument {
  const abort = new AbortController()
  let pending: Promise<string[]> | undefined
  let handClap: AudioBuffer | undefined
  const decoded = new Map<number, AudioBuffer>()
  const decoding = new Map<number, Promise<void>>()
  function bank() {
    // Vite 预构建依赖会移动 JS 文件，音色 URL 交给接入方构建器解析。
    return pending ??= (async () => {
      const location = url ?? (await import('./FluidR3-piano.txt?url')).default
      const response = await fetch(location, { signal: abort.signal })
      if (!response.ok) throw Error('钢琴音色加载失败，HTTP ' + response.status)
      const data = await response.text()
      const samples = Array.from(data.matchAll(/"data:audio\/mp3;base64,([^"]+)"/g), m => m[1])
      if (samples.length !== 88) throw Error('钢琴音色应包含 88 个 MP3 采样')
      return samples
    })().catch(error => {
      pending = undefined
      throw error
    })
  }
  function load(context: BaseAudioContext, key: number) {
    if (decoded.has(key)) return
    let task = decoding.get(key)
    if (!task) {
      task = bank().then(async samples => {
        const bytes = Uint8Array.from(atob(samples[key - 21]), c => c.charCodeAt(0))
        const buffer = await context.decodeAudioData(bytes.buffer)
        if (!abort.signal.aborted) {
          prepareTail(buffer)
          decoded.set(key, buffer)
        }
      }).finally(() => decoding.delete(key))
      decoding.set(key, task)
    }
    return task
  }
  return {
    async prepare(context, tones) {
      const keys = new Set(tones.filter(t => !t.percussion).map(t => sampleKey(t.pitch)))
      await Promise.all(Array.from(keys, k => load(context, k)))
    },
    create(context, sound) {
      const node = context.createBufferSource()
      if (sound.percussion) {
        node.buffer = handClap ??= pcmSample(context, clap)
        return node
      }
      const key = sampleKey(sound.pitch)
      node.buffer = decoded.get(key) ?? null
      if (!node.buffer) throw Error('钢琴采样尚未就绪')
      node.playbackRate.value = 2 ** ((sound.pitch - key) / 12)
      node.loopStart = loopStart(node.buffer) / node.buffer.sampleRate
      node.loopEnd = loopEnd(node.buffer) / node.buffer.sampleRate
      node.loop = (sound.offset + sound.duration) * node.playbackRate.value > node.loopEnd
      return node
    },
    dispose() {
      abort.abort()
      pending = undefined
      handClap = undefined
      decoded.clear()
    },
  }
}
