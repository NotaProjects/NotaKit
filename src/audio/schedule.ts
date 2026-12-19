import type { PlaybackTimeline } from '../engine/performance.js'
import { COUNT_IN, type MetronomeMode, type Output } from './output.js'
import type { LoopRange } from './index.js'

export type CountIn = 0 | 1 | 2
export interface RenderOptions {
  range?: LoopRange
  voice?: number
  metronome?: boolean
  metronomeMode?: MetronomeMode
  countIn?: CountIn
  signal?: AbortSignal
}

export function lower<T>(list: T[], before: (value: T) => boolean) {
  let lo = 0, hi = list.length
  while (lo < hi) {
    const mid = (lo + hi) >>> 1
    if (before(list[mid])) lo = mid + 1
    else hi = mid
  }
  return lo
}

// 按起播点的速度和完整拍型预备，弱起、复拍和混合拍都沿用 Core 的分组。
export function leadIn(data: PlaybackTimeline, from: number, rate: number, count: CountIn) {
  const bar = data.bars.find(b => b.end > from)
  const tempo = data.tempos[lower(data.tempos, t => t.time <= from) - 1]
  if (count && (!bar?.pulses.length || !tempo)) throw Error('起始小节没有固定拍号，请关闭预备拍')
  const clicks: { down: boolean; when: number; duration: number }[] = []
  let duration = 0
  for (let i = 0; i < count; i++) {
    for (const [index, pulse] of bar!.pulses.entries()) {
      const seconds = pulse * 60 / tempo.bpm / rate
      clicks.push({ down: index === 0, when: duration, duration: seconds })
      duration += seconds
    }
  }
  return {
    duration,
    schedule(output: Output, start: number) {
      for (const c of clicks) output.scheduleClick(COUNT_IN, c.down, start + c.when, c.duration)
    },
  }
}

export function schedule(output: Output, timeline: PlaybackTimeline, rate: number,
  from: number, until: number, when: number, limit: number, carry: boolean, voice?: number) {
  const { notes, clicks } = timeline
  const time = (t: number) => when + (t - from) / rate
  for (let i = carry ? 0 : lower(notes, n => n.start < from); i < notes.length; i++) {
    const n = notes[i]
    if (n.start >= until) break
    if ((voice !== undefined && n.voice !== voice) || n.end <= from || (n.percussion && n.start < from)) continue
    const start = Math.max(from, n.start)
    output.schedule({ ...n, when: time(start), duration: (Math.min(limit, n.end) - start) / rate,
      offset: (start - n.start) / rate })
  }
  for (let i = lower(clicks, c => c.time < from); i < clicks.length && clicks[i].time < until; i++) {
    const c = clicks[i]
    output.scheduleClick(0, c.down, time(c.time), (limit - c.time) / rate)
  }
}

export async function render(data: PlaybackTimeline, source: Output, rate: number, options: RenderOptions) {
  const { range = { from: 0, to: data.duration }, voice, signal } = options
  const { from, to } = range
  if (!(from >= 0 && to > from && to <= data.duration)) throw Error('所选范围没有可演奏的时长')
  if (voice !== undefined && !data.voices.some(v => v.id === voice)) throw Error('找不到要导出的声部')
  const intro = leadIn(data, from, rate, options.countIn ?? 0)
  const sampleRate = 44100
  const length = Math.ceil((intro.duration + (to - from) / rate) * sampleRate)
  signal?.throwIfAborted()
  let context: OfflineAudioContext
  try { context = new OfflineAudioContext(2, length, sampleRate) }
  catch { throw Error('浏览器无法创建离线音频，请缩小导出范围后重试') }
  const output = source.forRender(context, options.metronome, options.metronomeMode)
  try {
    await output.prepare(data.notes.filter(n => n.start < to && n.end > from && (voice === undefined || n.voice === voice)), intro.duration > 0)
    signal?.throwIfAborted()
    intro.schedule(output, 0)
    schedule(output, data, rate, from, to, intro.duration, to, true, voice)
    const audio = await context.startRendering()
    signal?.throwIfAborted()
    return audio
  } finally {
    output.dispose()
  }
}
