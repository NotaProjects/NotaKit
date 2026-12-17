// 移植 Dolce play/midi.rs 的 Type 1 轨道编码。只读取演奏时间轴，不解析曲谱。
export interface MidiTimeline {
  beats: number
  tempos: readonly { beat: number; bpm: number }[]
  bars: readonly { beat: number; meter: [number, number] | null; fifths: number; minor: boolean }[]
  voices: readonly { id: number; name: string }[]
  notes: readonly {
    beat: number; endBeat: number; voice: number; pitch: number; percussion: boolean; velocity: number
  }[]
}

const ppq = 960
const tick = (beat: number) => Math.round(beat * ppq)
const u16 = (n: number) => [n >>> 8 & 255, n & 255]
function variable(n: number) {
  if (!Number.isSafeInteger(n) || n < 0 || n > 0xfffffff) throw RangeError('MIDI 时间或数据长度超出范围')
  const bytes = [n & 127]
  while ((n >>>= 7)) bytes.unshift(128 | n & 127)
  return bytes
}
type Event = [tick: number, order: number, bytes: number[]]

function track(events: Event[], end: number) {
  const data: number[] = []
  let prev = 0
  for (const [at, , bytes] of events.sort(([a, x], [b, y]) => a - b || x - y)) {
    data.push(...variable(at - prev), ...bytes)
    prev = at
  }
  data.push(...variable(Math.max(end - prev, 0)), 255, 47, 0)
  return Uint8Array.from([77, 84, 114, 107, ...u16(data.length >>> 16), ...u16(data.length), ...data])
}

export function exportMIDI(timeline: MidiTimeline): Uint8Array {
  const conductor: Event[] = timeline.tempos.map(t => {
    const tempo = Math.round(60_000_000 / t.bpm)
    if (!(tempo > 0 && tempo <= 0xffffff)) throw RangeError('速度超出 MIDI 表示范围')
    return [tick(t.beat), 0, [255, 81, 3, tempo >>> 16, ...u16(tempo)]]
  })
  let last: MidiTimeline['bars'][number] | undefined
  for (const bar of timeline.bars) {
    const at = tick(bar.beat)
    if (bar.meter && String(last?.meter) !== String(bar.meter)) {
      const [n, unit] = bar.meter
      if (n > 255) throw RangeError('拍号分子超过 MIDI 上限')
      conductor.push([at, 1, [255, 88, 4, n, Math.log2(unit), 24, 8]])
    }
    if (last?.fifths !== bar.fifths || last?.minor !== bar.minor)
      conductor.push([at, 2, [255, 89, 2, bar.fifths & 255, Number(bar.minor)]])
    last = bar
  }
  const end = tick(timeline.beats)
  const chunks = [track(conductor, end)]
  const parts = new Map<number, Event[]>()
  const channels = new Map<number, number>()
  for (const v of timeline.voices) {
    const events: Event[] = []
    if (v.name) {
      const text = new TextEncoder().encode(v.name)
      events.push([0, -1, [255, 3, ...variable(text.length), ...text]])
    }
    parts.set(v.id, events)
  }
  for (const n of timeline.notes) {
    const events = parts.get(n.voice)
    if (!events) throw Error('MIDI 音符声部不存在')
    if (!n.percussion && !channels.has(n.voice)) {
      const i = channels.size
      if (i >= 15) throw RangeError('单端口 MIDI 最多支持 15 条独立旋律声部')
      channels.set(n.voice, i >= 9 ? i + 1 : i)
    }
    const channel = n.percussion ? 9 : channels.get(n.voice)!
    const start = tick(n.beat)
    events.push([start, 1, [144 | channel, n.pitch, n.velocity]],
      [Math.max(start + 1, tick(n.endBeat)), 0, [128 | channel, n.pitch, 0]])
  }
  for (const events of parts.values()) chunks.push(track(events, end))
  const bytes = new Uint8Array(14 + chunks.reduce((n, c) => n + c.length, 0))
  bytes.set([77, 84, 104, 100, 0, 0, 0, 6, 0, 1, ...u16(chunks.length), ...u16(ppq)])
  let i = 14
  for (const chunk of chunks) { bytes.set(chunk, i); i += chunk.length }
  return bytes
}
