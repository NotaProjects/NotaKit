import type { PlaybackPosition, PlaybackSession, PlaybackTarget, PlaybackTimeline, PlaybackTone } from '../engine/performance.js'
import type { Instrument } from './piano.js'
import { COUNT_IN, level, Output, type MetronomeSound, type MetronomeMode, type AudioOptions, type VoiceMix } from './output.js'
import { leadIn, lower, render, schedule, type CountIn, type RenderOptions } from './schedule.js'
export type { CountIn, RenderOptions }
export type * from './bank.js'
export { instruments } from '../engine/instruments.js'
export { matchPreset } from './bank.js'
export { fluidPiano, type InstrumentTone, type Instrument, type SoundRequest } from './piano.js'
export type { MetronomeSound, MetronomeMode, AudioOptions, VoiceMix }
export { voiceLevel } from './output.js'
export type * from '../engine/performance.js'

export interface PreviewOptions {
  enabled?: boolean
  chord?: boolean
  volume?: number
  duration?: number
}
export interface LoopRange { from: number; to: number }
export interface PlayerState {
  status: 'stopped' | 'loading' | 'playing' | 'paused'
  position: number
  duration: number
  rate: number
  cursor: PlaybackPosition | null
  loop: LoopRange | null
}

export function timeAt(timeline: PlaybackTimeline, target: PlaybackTarget): number {
  const occurrence = target.occurrence ?? 1
  const time = 'bar' in target
    ? timeline.bars.find(b => b.bar === target.bar && b.occurrence === occurrence)?.start
    : timeline.anchors.find(a => a.events.includes(target.event) && a.occurrence === occurrence)?.time
  if (time === undefined) throw RangeError('演奏顺序中找不到该位置')
  return time
}

export function createPlayer(options: AudioOptions = {}) {
  const output = new Output(options)
  const listeners = new Set<(state: PlayerState) => void>()
  let timeline: PlaybackTimeline | undefined
  let session: PlaybackSession | undefined
  let detach: (() => void) | undefined
  let status: PlayerState['status'] = 'stopped'
  let rate = 1, origin = 0, started = 0, fed = 0, next = 0
  let countIn: CountIn = 0
  let located = false
  let loop: LoopRange | null = null
  let generation = 0, audition = 0
  let timer: ReturnType<typeof setInterval> | undefined
  let disposed = false
  let preview: Required<PreviewOptions> = { enabled: false, volume: 0.8, chord: false, duration: 0.32 }
  function check() {
    if (disposed) throw Error('播放器已释放')
  }
  function material() {
    check()
    if (!timeline && session) {
      timeline = session.getPlaybackTimeline()
      output.resetMix(new Set(timeline.voices.map(v => v.id)))
    }
    if (!timeline) throw Error('请先加载时间轴或绑定编辑会话')
    return timeline
  }
  function position() {
    if (status !== 'playing') return origin
    const t = origin + Math.max(0, output.now - started) * rate
    return loop && t >= loop.to ? loop.from + (t - loop.to) % (loop.to - loop.from) :
      Math.min(t, timeline!.duration)
  }
  function snapshot(): PlayerState {
    const t = position()
    const anchors = timeline?.anchors ?? []
    const show = status !== 'stopped'
    const cursor = show ? anchors[lower(anchors, a => a.time <= t) - 1] ?? null : null
    return { status, position: t, duration: timeline?.duration ?? 0, rate, cursor, loop }
  }
  function notify() {
    const state = snapshot()
    for (const listener of listeners) {
      try { listener(state) } catch (error) { report(error) }
    }
  }
  function subscribe(listener: (state: PlayerState) => void) {
    check()
    listeners.add(listener)
    listener(snapshot())
    return () => { listeners.delete(listener) }
  }
  function report(error: unknown) {
    if (options.onError) options.onError(error)
    else console.error('乐谱播放失败', error)
  }
  function cancel() {
    generation++
    audition++
    if (timer !== undefined) clearInterval(timer)
    timer = undefined
    output.silence()
  }
  function stop() {
    cancel()
    status = 'stopped'
    origin = 0
    notify()
  }
  function pause() {
    if (status !== 'playing' && status !== 'loading') return
    origin = position()
    cancel()
    status = 'paused'
    notify()
  }

  // 与 Dolce player.ts 一样提前递交有限窗口。同一个音频时钟也负责节拍和循环接缝。
  function tick() {
    if (status !== 'playing') return
    const duration = timeline!.duration
    const elapsed = Math.max(0, output.now - started) * rate
    if (!loop && elapsed + origin >= duration) {
      cancel()
      status = 'stopped'
      origin = duration
      notify()
      return
    }
    let carry = fed === 0 || fed < elapsed
    if (fed < elapsed) {
      // 标签页恢复时窗口可能已经过期。先撤掉仍在响的长音，再按当前偏移续播。
      output.silence()
      fed = elapsed
      next = position()
    }
    const ahead = elapsed + 1.2 * rate
    // fed 始终单调递增，在音频线程提前排好下一遍，避免定时器引入循环间隙。
    const limit = loop?.to ?? duration
    while (ahead - fed > 1e-9 && next < limit) {
      const until = Math.min(limit, next + (ahead - fed))
      schedule(output, timeline!, rate, next, until, started + fed / rate, limit, carry || next === loop?.from)
      fed += until - next
      next = loop && until === limit ? loop.from : until
      carry = false
    }
    notify()
  }
  function begin(withCountIn = false) {
    output.silence()
    if (loop && (origin < loop.from || origin >= loop.to)) origin = loop.from
    const start = output.now + 0.015
    const intro = leadIn(timeline!, origin, rate, withCountIn ? countIn : 0)
    intro.schedule(output, start)
    started = start + intro.duration
    fed = 0
    next = origin
    status = 'playing'
    if (timer === undefined) timer = setInterval(() => {
      try { tick() } catch (err) { stop(); report(err) }
    }, 30)
    tick()
  }
  async function play(target?: number | PlaybackTarget) {
    const data = material()
    if (!data.duration) throw Error('乐谱没有可演奏的时长')
    const withCountIn = target !== undefined || status !== 'paused' || located
    located = false
    const start = target === undefined ? position() : resolve(target)
    cancel()
    if (target !== undefined && loop && (start < loop.from || start >= loop.to)) loop = null
    origin = start >= data.duration ? 0 : start
    const id = generation
    status = 'loading'
    notify()
    if (id !== generation) return
    try {
      await output.prepare(data.notes, withCountIn && countIn > 0)
      if (id === generation) begin(withCountIn)
    } catch (e) {
      if (id !== generation) return
      stop()
      throw e
    }
  }
  function resolve(t: number | PlaybackTarget) {
    const data = material()
    if (typeof t !== 'number') return timeAt(data, t)
    if (!Number.isFinite(t)) throw RangeError('播放位置应为秒数')
    return Math.min(data.duration, Math.max(0, t))
  }
  function seek(t: number | PlaybackTarget) {
    origin = resolve(t)
    located = status !== 'playing' && status !== 'loading'
    if (loop && (origin < loop.from || origin >= loop.to)) loop = null
    if (status === 'playing') begin()
    else {
      audition++
      output.silence()
      if (status === 'stopped') status = 'paused'
      notify()
    }
  }
  function setRate(value: number) {
    check()
    if (!(value >= 0.25 && value <= 4)) throw RangeError('速度倍率应在 0.25 到 4 之间')
    origin = position()
    rate = value
    if (status === 'playing') begin()
    else notify()
  }
  function setLoop(range: LoopRange | null) {
    check()
    if (range && !(range.from >= 0 && range.to <= material().duration && range.to - range.from >= 0.05))
      throw RangeError('请在乐谱内选择至少 0.05 秒的循环区间')
    origin = position()
    loop = range && Object.freeze({ ...range })
    if (status === 'playing') begin()
    else notify()
  }
  function setPreview(change: PreviewOptions) {
    check()
    const next = { ...preview, ...change }
    level(next.volume)
    if (!(next.duration > 0 && next.duration <= 10)) throw RangeError('试听时长应大于 0 且不超过 10 秒')
    preview = next
    if (!next.enabled && status !== 'playing' && status !== 'loading') {
      audition++
      output.silence()
    }
  }
  async function previewTones(tones: PlaybackTone[], note?: number, voice = -1, explicit = false) {
    if (disposed || (!explicit && !preview.enabled) || !tones.length || status === 'playing' || status === 'loading') return
    const current = ++audition
    const requested = performance.now()
    const chord = preview.chord ? tones : [tones.find(t => t.note === note) ?? tones[0]]
    try {
      await output.prepare(chord.map(t => ({ ...t, voice, velocity: 92 })))
      if (current !== audition || (!explicit && !output.hasInstrument(voice) && performance.now() - requested > 500)) return
      output.silence()
      const when = output.now
      for (const tone of chord) output.schedule({
        ...tone, when, duration: explicit ? 0.85 : preview.duration, offset: 0, velocity: 92, voice,
      }, explicit ? 1 : preview.volume)
    } catch (error) {
      if (current === audition && explicit) throw error
      if (current === audition) report(error)
    }
  }
  function reset() {
    cancel()
    detach?.()
    detach = undefined
    session = timeline = undefined
    loop = null
    output.resetMix()
    status = 'stopped'
    origin = 0
  }
  function load(value: PlaybackTimeline) {
    check()
    reset()
    timeline = value
    notify()
  }
  function bindEditor(editor: PlaybackSession, config?: PreviewOptions) {
    check()
    reset()
    session = editor
    if (config) setPreview(config)
    let suppress = false
    detach = editor.onPlayback(event => {
      if (event.type === 'dispose') { reset(); notify(); return }
      if (event.type === 'change') {
        if (status === 'playing' || status === 'loading') {
          suppress = true
          queueMicrotask(() => { suppress = false })
        }
        timeline = undefined
        loop = null
        stop()
      } else if (event.type === 'preview' && !suppress) void previewTones(event.tones, event.note, event.voice)
    })
    notify()
    const binding = detach
    return () => { if (detach === binding) { reset(); notify() } }
  }
  function dispose() {
    if (disposed) return
    disposed = true
    reset()
    notify()
    listeners.clear()
    output.dispose()
  }
  return {
    get state() { return snapshot() },
    get timeline() { return material() },
    load, bindEditor, subscribe, play, pause, stop, seek, setRate, setLoop, setPreview, dispose,
    previewTones: (tones: PlaybackTone[], note?: number, voice?: number) => previewTones(tones, note, voice),
    audition(voice: number, tone: PlaybackTone) {
      if (status === 'playing' || status === 'loading') pause()
      return previewTones([tone], undefined, voice, true)
    },
    playSelection: () => play(session?.getPlaybackTarget() ?? 0),
    prepare: () => output.prepare(material().notes),
    setVolume: (value: number) => output.setVolume(value),
    setCountIn: (bars: CountIn) => { countIn = bars },
    setMetronomeVolume: (value: number) => output.setMetronomeVolume(value),
    render: (options: RenderOptions = {}) => render(material(), output, rate, { countIn, ...options }),
    setMetronome(enabled: boolean) {
      if (output.metronome(enabled) && (status === 'playing' || status === 'loading')) {
        const id = generation
        void output.prepareClicks().then(() => {
          if (id === generation && status === 'playing' && output.now >= started) {
            origin = position()
            begin()
          }
        }).catch(report)
      }
    },
    setMetronomeSound(sound: MetronomeSound) {
      check()
      if (status === 'playing' || status === 'loading') pause()
      audition++
      output.silence()
      output.setMetronomeSound(sound)
    },
    async auditionMetronome() {
      check()
      if (status === 'playing' || status === 'loading') pause()
      const current = ++audition
      await output.prepare([], true)
      if (current !== audition) return
      output.silence()
      const start = output.now + 0.015
      output.scheduleClick(COUNT_IN, true, start, 0.45)
      output.scheduleClick(COUNT_IN, false, start + 0.45, 0.45)
    },
    // 声部借用外部音源，释放由拥有音源的宿主负责。
    setInstrument(id: number, instrument?: Instrument) {
      check()
      if (status === 'playing' || status === 'loading') pause()
      audition++
      output.silence()
      output.setInstrument(id, instrument)
    },
    setVoice: (id: number, mix: VoiceMix) => output.setMix(id, mix),
  }
}

export type NotaPlayer = ReturnType<typeof createPlayer>
