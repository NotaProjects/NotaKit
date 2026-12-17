import type { PlaybackPosition, PlaybackSession, PlaybackTarget, PlaybackTimeline, PlaybackTone } from '../engine/performance.js'
import { level, Output, type AudioOptions, type VoiceMix } from './output.js'
export { fluidPiano, type Instrument, type SoundRequest } from './piano.js'
export type { AudioOptions, VoiceMix }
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

function lower<T>(list: T[], before: (value: T) => boolean) {
  let lo = 0, hi = list.length
  while (lo < hi) {
    const mid = (lo + hi) >>> 1
    if (before(list[mid])) lo = mid + 1
    else hi = mid
  }
  return lo
}

export function createPlayer(options: AudioOptions = {}) {
  const output = new Output(options)
  const listeners = new Set<(state: PlayerState) => void>()
  let timeline: PlaybackTimeline | undefined
  let session: PlaybackSession | undefined
  let detach: (() => void) | undefined
  let status: PlayerState['status'] = 'stopped'
  let rate = 1, origin = 0, started = 0, fed = 0, next = 0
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
  function schedule(from: number, until: number, when: number, limit: number, carry: boolean) {
    const { notes, clicks } = timeline!
    const time = (t: number) => when + (t - from) / rate
    for (let i = carry ? 0 : lower(notes, n => n.start < from); i < notes.length; i++) {
      const n = notes[i]
      if (n.start >= until) break
      if (n.end <= from || (n.percussion && n.start < from)) continue
      const start = Math.max(from, n.start)
      output.schedule({ ...n, when: time(start), duration: (Math.min(limit, n.end) - start) / rate,
        offset: (start - n.start) / rate })
    }
    for (let i = lower(clicks, c => c.time < from); i < clicks.length && clicks[i].time < until; i++) {
      const c = clicks[i]
      output.schedule({ voice: 0, note: null, pitch: c.down ? 76 : 77, percussion: true,
        velocity: c.down ? 115 : 80, when: time(c.time), offset: 0, duration: (limit - c.time) / rate })
    }
  }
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
      schedule(next, until, started + fed / rate, limit, carry || next === loop?.from)
      fed += until - next
      next = loop && until === limit ? loop.from : until
      carry = false
    }
    notify()
  }
  function begin() {
    output.silence()
    if (loop && (origin < loop.from || origin >= loop.to)) origin = loop.from
    started = output.now + 0.015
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
    const start = target === undefined ? position() : resolve(target)
    cancel()
    if (target !== undefined && loop && (start < loop.from || start >= loop.to)) loop = null
    origin = start >= data.duration ? 0 : start
    const id = generation
    status = 'loading'
    notify()
    if (id !== generation) return
    try {
      await output.prepare(data.notes)
      if (id === generation) begin()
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
  async function previewTones(tones: PlaybackTone[], note?: number) {
    if (disposed || !preview.enabled || !tones.length || status === 'playing' || status === 'loading') return
    const current = ++audition
    const requested = performance.now()
    const chord = preview.chord ? tones : [tones.find(t => t.note === note) ?? tones[0]]
    try {
      await output.prepare(chord)
      if (current !== audition || performance.now() - requested > 500) return
      output.silence()
      const when = output.now
      for (const tone of chord) output.schedule({
        ...tone, when, duration: preview.duration, offset: 0, velocity: 92, voice: -1,
      }, preview.volume)
    } catch (error) {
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
      } else if (event.type === 'preview' && !suppress) void previewTones(event.tones, event.note)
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
    load, bindEditor, subscribe, play, pause, stop, seek, setRate, setLoop, setPreview, previewTones, dispose,
    playSelection: () => play(session?.getPlaybackTarget() ?? 0),
    prepare: () => output.prepare(material().notes),
    setVolume: (value: number) => output.setVolume(value),
    setMetronome: (enabled: boolean) => output.metronome(enabled),
    setVoice: (id: number, mix: VoiceMix) => output.setMix(id, mix),
  }
}

export type NotaPlayer = ReturnType<typeof createPlayer>
