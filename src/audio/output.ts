import { fluidPiano, woodblock, type Instrument, type SoundRequest } from './piano.js'
import type { PlaybackTone } from '../engine/performance.js'

export interface AudioOptions {
  context?: AudioContext
  destination?: AudioNode
  instrument?: Instrument
  volume?: number
  metronome?: boolean
  onError?: (error: unknown) => void
}

export interface VoiceMix {
  volume?: number
  mute?: boolean
  solo?: boolean
}

export function level(value: number) {
  if (!Number.isFinite(value) || value < 0 || value > 1) throw RangeError('音量应在 0 到 1 之间')
  return value
}

export class Output {
  private context?: AudioContext
  private master?: GainNode
  private voices = new Map<number, GainNode>()
  private mix = new Map<number, VoiceMix>()
  private active = new Map<AudioScheduledSourceNode, GainNode>()
  private instrument: Instrument
  private volume: number
  private click: boolean

  constructor(private options: AudioOptions) {
    this.volume = level(options.volume ?? 0.8)
    this.click = !!options.metronome
    this.instrument = options.instrument ?? fluidPiano()
  }

  get now() { return this.context?.currentTime ?? 0 }

  async prepare(tones: readonly PlaybackTone[]) {
    if (!this.context) {
      const Audio = globalThis.AudioContext ?? (globalThis as typeof globalThis & { webkitAudioContext?: typeof AudioContext }).webkitAudioContext
      const ctx = this.options.context ?? (Audio && new Audio())
      if (!ctx) throw Error('当前浏览器不支持 Web Audio')
      const master = ctx.createGain()
      master.gain.value = this.volume
      master.connect(this.options.destination ?? ctx.destination)
      this.context = ctx
      this.master = master
    }
    const ctx = this.context
    // 保留用户手势，不能等采样加载完再唤醒 Safari。
    await Promise.all([ctx.state === 'running' ? undefined : ctx.resume(), this.instrument.prepare(ctx, tones)])
  }

  setVolume(value: number) {
    this.volume = level(value)
    if (this.master) this.master.gain.value = value
  }
  metronome(enabled: boolean) {
    this.click = enabled
    this.remix()
  }
  setMix(id: number, change: VoiceMix) {
    if (change.volume !== undefined) level(change.volume)
    this.mix.set(id, { ...this.mix.get(id), ...change })
    this.remix()
  }
  resetMix(keep = new Set<number>()) {
    for (const id of this.mix.keys()) if (!keep.has(id)) this.mix.delete(id)
    for (const [id, bus] of this.voices) {
      if (keep.has(id)) continue
      bus.disconnect()
      this.voices.delete(id)
    }
    this.remix()
  }
  private remix() {
    const solo = [...this.mix.values()].some(v => v.solo)
    for (const [id, bus] of this.voices) {
      const track = this.mix.get(id)
      bus.gain.value = id === 0 ? Number(this.click) :
        track?.mute || (solo && !track?.solo) ? 0 : track?.volume ?? 1
    }
  }
  private bus(id: number) {
    if (id < 0) return this.master!
    let bus = this.voices.get(id)
    if (!bus) {
      bus = this.context!.createGain()
      bus.connect(this.master!)
      this.voices.set(id, bus)
      this.remix()
    }
    return bus
  }

  schedule(sound: SoundRequest, volume = 1) {
    const ctx = this.context!
    const { when, voice, percussion, duration, velocity } = sound
    const end = when + (percussion ? Math.min(0.085, duration) : duration)
    if (end <= ctx.currentTime || duration <= 0 || volume === 0) return
    const source = voice === 0 ? woodblock(ctx, sound.pitch === 76 ? 1760 : 1320) : this.instrument.create(ctx, sound)
    const env = ctx.createGain()
    const peak = volume * (velocity / 127) ** 1.5 * (percussion ? 0.2 : 0.95)
    const decay = (s: number) => peak * Math.exp(-0.26 * Math.max(0, sound.offset + s - 1.5))
    const attack = Math.min(0.003, (end - when) / 4)
    env.gain.setValueAtTime(0, when)
    env.gain.linearRampToValueAtTime(decay(0), when + attack)
    if (percussion) env.gain.exponentialRampToValueAtTime(0.0001, end)
    else {
      const release = end - Math.min(0.08, duration / 3)
      const sustain = when + 1.5 - sound.offset
      if (sustain > when + attack && sustain < release) env.gain.setValueAtTime(peak, sustain)
      env.gain.linearRampToValueAtTime(decay(release - when), release)
      env.gain.linearRampToValueAtTime(0, end)
    }
    source.connect(env).connect(this.bus(voice))
    this.active.set(source, env)
    source.onended = () => {
      this.active.delete(source)
      source.disconnect()
      env.disconnect()
    }
    if ('buffer' in source) {
      const sample = source as AudioBufferSourceNode
      let offset = sound.offset * sample.playbackRate.value
      if (sample.loop && sample.loopEnd > sample.loopStart && offset > sample.loopEnd)
        offset = sample.loopStart + (offset - sample.loopStart) % (sample.loopEnd - sample.loopStart)
      sample.start(when, offset)
    } else source.start(when)
    source.stop(end)
  }

  silence() {
    // stop 也撤销已经提前排入音频线程、尚未起音的节点。
    for (const [source, env] of this.active) {
      env.disconnect()
      source.disconnect()
      source.onended = null
      try { source.stop() } catch { /* 节点已经结束 */ }
    }
    this.active.clear()
  }
  dispose() {
    this.silence()
    this.resetMix()
    this.master?.disconnect()
    this.instrument.dispose?.()
    if (this.context && !this.options.context && this.context.state !== 'closed') void this.context.close()
    this.context = undefined
    this.master = undefined
  }
}
