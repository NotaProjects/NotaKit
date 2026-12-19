import { fluidPiano, type Instrument, type InstrumentTone, type SoundRequest } from './piano.js'
import { clap, pcmSample } from './percussion.js'
import { high, low } from './woodblocks.js'

export type MetronomeMode = 'meter' | 'strong' | 'weak'
export type MetronomeSound = 'woodblock' | 'clap' | { instrument: Instrument; strong: number; weak: number }
export const COUNT_IN = -2

export interface AudioOptions {
  context?: AudioContext
  destination?: AudioNode
  instrument?: Instrument
  volume?: number
  metronome?: boolean
  metronomeSound?: MetronomeSound
  metronomeVolume?: number
  onError?: (error: unknown) => void
}

export interface VoiceMix {
  volume?: number
  mute?: boolean
  solo?: boolean
}

export function voiceLevel(track: VoiceMix | undefined, solo: boolean) {
  return track?.mute || (solo && !track?.solo) ? 0 : track?.volume ?? 1
}

export function level(value: number) {
  if (!Number.isFinite(value) || value < 0 || value > 1) throw RangeError('音量应在 0 到 1 之间')
  return value
}

export class Output {
  private metronomeMode: MetronomeMode = 'meter'
  private clickSound: MetronomeSound = 'woodblock'
  private clickReady = false
  private handClap?: AudioBuffer
  private highBlock?: AudioBuffer
  private lowBlock?: AudioBuffer
  private context?: AudioContext | OfflineAudioContext
  private master?: GainNode
  private voices = new Map<number, GainNode>()
  private mix = new Map<number, VoiceMix>()
  private active = new Map<AudioScheduledSourceNode, GainNode>()
  private routes = new Map<number, Instrument>()
  private instrument: Instrument
  private volume: number
  private click: boolean
  private clickLevel: number

  constructor(private options: AudioOptions, private offline?: OfflineAudioContext) {
    this.setMetronomeSound(options.metronomeSound ?? 'woodblock')
    this.clickLevel = level(options.metronomeVolume ?? 0.8)
    this.volume = level(options.volume ?? 0.8)
    this.click = !!options.metronome
    this.instrument = options.instrument ?? fluidPiano()
  }

  get now() { return this.context?.currentTime ?? 0 }

  hasInstrument(voice: number) { return this.routes.has(voice) }

  setInstrument(voice: number, instrument?: Instrument) {
    if (instrument) this.routes.set(voice, instrument)
    else this.routes.delete(voice)
  }

  setMetronomeSound(sound: MetronomeSound) {
    if (typeof sound === 'object' && [sound.strong, sound.weak].some(k => !Number.isInteger(k) || k < 0 || k > 127))
      throw RangeError('节拍器 MIDI 键应为 0 到 127 的整数')
    this.clickSound = typeof sound === 'object' ? { ...sound } : sound
    this.clickReady = typeof sound === 'string'
  }

  private beat(strong: boolean) {
    const pitch = typeof this.clickSound === 'object' ? this.clickSound[strong ? 'strong' : 'weak'] : strong ? 76 : 77
    return { pitch, velocity: strong ? 112 : 84, percussion: false, note: null }
  }

  async prepareClicks() {
    const sound = this.clickSound
    if (typeof sound === 'string' || this.clickReady || !this.context) return
    const beats = this.metronomeMode === 'meter' ? [true, false] : [this.metronomeMode === 'strong']
    await sound.instrument.prepare(this.context, beats.map(strong => this.beat(strong)))
    if (sound === this.clickSound) this.clickReady = true
  }

  async prepare(tones: readonly InstrumentTone[], countIn?: boolean) {
    if (!this.context) {
      const Audio = globalThis.AudioContext ?? (globalThis as typeof globalThis & { webkitAudioContext?: typeof AudioContext }).webkitAudioContext
      const ctx = this.offline ?? this.options.context ?? (Audio && new Audio())
      if (!ctx) throw Error('当前浏览器不支持 Web Audio')
      const master = ctx.createGain()
      master.gain.value = this.volume
      master.connect(this.options.destination ?? ctx.destination)
      this.context = ctx
      this.master = master
    }
    const ctx = this.context
    // 保留用户手势，不能等采样加载完再唤醒 Safari。
    const resume = this.offline || ctx.state === 'running' ? undefined : ctx.resume()
    const groups = new Map<Instrument, InstrumentTone[]>()
    for (const tone of tones) {
      const instrument = this.routes.get(tone.voice ?? -1) ?? this.instrument
      const group = groups.get(instrument)
      if (group) group.push(tone)
      else groups.set(instrument, [tone])
    }
    const clicks = countIn !== undefined && (this.click || countIn) ? this.prepareClicks() : undefined
    await Promise.all([resume, clicks, ...Array.from(groups, ([instrument, group]) => instrument.prepare(ctx, group))])
  }

  setVolume(value: number) {
    this.volume = level(value)
    if (this.master) this.master.gain.value = value
  }
  metronome(enabled: boolean) {
    this.click = enabled
    this.remix()
    return enabled && !this.clickReady
  }
  setMetronomeVolume(value: number) {
    this.clickLevel = level(value)
    this.remix()
  }
  // 离线图只借用采样，不共享播放节点或时钟。
  forRender(context: OfflineAudioContext, metronome = this.click, mode: MetronomeMode = 'meter') {
    const output = new Output({ volume: this.volume, instrument: this.instrument,
      metronome, metronomeSound: this.clickSound, metronomeVolume: this.clickLevel }, context)
    output.metronomeMode = mode
    output.routes = new Map(this.routes)
    output.mix = new Map(this.mix)
    return output
  }
  setMix(id: number, change: VoiceMix) {
    if (change.volume !== undefined) level(change.volume)
    this.mix.set(id, { ...this.mix.get(id), ...change })
    this.remix()
  }
  resetMix(keep = new Set<number>()) {
    for (const id of this.routes.keys()) if (!keep.has(id)) this.routes.delete(id)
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
      // 预备拍和全程节拍共用音量，但开关相互独立。
      bus.gain.value = id === COUNT_IN ? this.clickLevel : id === 0 ? (this.click ? this.clickLevel : 0) :
        voiceLevel(this.mix.get(id), solo)
    }
  }
  private bus(id: number) {
    if (id === -1) return this.master!
    let bus = this.voices.get(id)
    if (!bus) {
      bus = this.context!.createGain()
      bus.connect(this.master!)
      this.voices.set(id, bus)
      this.remix()
    }
    return bus
  }

  scheduleClick(voice: number, down: boolean, when: number, duration: number) {
    const ctx = this.context!
    if (duration <= 0 || when + duration <= ctx.currentTime) return
    const strong = this.metronomeMode === 'meter' ? down : this.metronomeMode === 'strong'
    if (typeof this.clickSound === 'object') {
      if (!this.clickReady) return
      const length = Math.min(duration, 0.32)
      const source = this.clickSound.instrument.create(ctx, {
        ...this.beat(strong), voice, when, duration: length, offset: 0,
      })
      const env = ctx.createGain()
      env.gain.setValueAtTime(strong ? 1 : 0.75, when + Math.max(0, length - 0.06))
      env.gain.linearRampToValueAtTime(0, when + length)
      this.start(source, env, voice, when, when + length, 0)
      return
    }
    const source = ctx.createBufferSource()
    source.buffer = this.clickSound === 'clap' ? (this.handClap ??= pcmSample(ctx, clap))
      : strong ? (this.highBlock ??= pcmSample(ctx, high)) : (this.lowBlock ??= pcmSample(ctx, low))
    this.oneShot(source, voice, when, duration, strong ? 0.86 : 0.62)
  }

  private oneShot(source: AudioBufferSourceNode, voice: number, when: number, duration: number, gain: number) {
    // 保留原采样的起音和自然衰减，仅在边界处淡出。
    const length = Math.min(duration, source.buffer!.duration)
    const env = this.context!.createGain()
    env.gain.setValueAtTime(gain, when + Math.max(0, length - 0.005))
    env.gain.linearRampToValueAtTime(0, when + length)
    this.start(source, env, voice, when, when + length, 0)
  }

  schedule(sound: SoundRequest, volume = 1) {
    const ctx = this.context!
    const { when, voice, percussion, duration, velocity } = sound
    const instrument = this.routes.get(voice) ?? this.instrument
    const end = when + (percussion && !instrument.shaped ? Math.min(0.085, duration) : duration)
    if (end <= ctx.currentTime || duration <= 0 || volume === 0) return
    const source = instrument.create(ctx, sound)
    if (instrument.shaped) {
      const env = ctx.createGain()
      env.gain.setValueAtTime(volume, end - Math.min(0.025, duration / 3))
      env.gain.linearRampToValueAtTime(0, end)
      this.start(source, env, voice, when, end, sound.offset)
      return
    }
    if (percussion && 'buffer' in source && source.buffer) {
      this.oneShot(source as AudioBufferSourceNode, voice, when, duration, volume * (velocity / 127) ** 1.5)
      return
    }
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
    this.start(source, env, voice, when, end, sound.offset)
  }

  private start(source: AudioScheduledSourceNode, env: GainNode, voice: number, when: number, end: number, elapsed: number) {
    source.connect(env).connect(this.bus(voice))
    this.active.set(source, env)
    source.onended = () => {
      this.active.delete(source)
      source.disconnect()
      env.disconnect()
    }
    if ('buffer' in source) {
      const sample = source as AudioBufferSourceNode
      let offset = elapsed * sample.playbackRate.value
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
    if (!this.offline) this.instrument.dispose?.()
    if (this.context && 'close' in this.context && !this.options.context && this.context.state !== 'closed') void this.context.close()
    this.context = undefined
    this.master = undefined
  }
}
