import { checkEvents, checkNotes } from './limits.js'
import { supported, check } from './diagnostics.js'
import {
  tripletUnit,
  events,
  notes,
  firstEvent,
  type Pitch,
  type Note,
  type Duration,
  type Event,
  type Line,
  type Voice,
  type Part,
  type Lyric,
  type Mark,
  type Music,
  type Score,
} from './model.js'
import { tempoNames, fifths } from './theory.js'

export class Builder {
  tempoUnit = '4'
  expression = ''
  tempo?: string
  next = 1
  private eventCount = 0
  private noteCount = 0

  music: Music = {
    key: 'C',
    meter: 'none',
    parts: [],
    measures: [],
    boundaries: [],
    marks: [],
    groups: [],
    staff_groups: [],
  }
  score: Score = { view: 'Staff', print: { hide: [] }, body: { Music: this.music } }
  part(name = '') {
    const p: Part = { id: this.next++, name, staves: [], voices: [] }
    this.music.parts.push(p)
    return p
  }
  staff(p: Part, clef = 'Treble') {
    const s = { id: this.next++, name: '', clef }
    p.staves.push(s)
    return s
  }
  voice(p: Part, staff: number, name = '') {
    const v = { id: this.next++, staff, name }
    p.voices.push(v)
    return v
  }
  bar(i: number) {
    const m = this.music
    if (!m.measures[i]) {
      check(i === m.measures.length, '小节不连续')
      m.measures.push({ id: this.next++, pickup: false, cancel: false, voices: {} })
      if (!i) m.boundaries.push({ id: this.next++, line: 'Omitted', flow: 'Auto' })
      m.boundaries.push({ id: this.next++, line: 'Omitted', flow: 'Auto' })
    }
    return m.measures[i]
  }
  line(i: number, line: Line) {
    const b = this.music.boundaries[i]
    check(b, '小节线位置错误')
    if (typeof line === 'object' && typeof b.line === 'object')
      line = {
        Repeat: { start: line.Repeat.start || b.line.Repeat.start, end: line.Repeat.end ?? b.line.Repeat.end },
      }
    if (b.line === 'Omitted' || b.line === 'Single' || typeof line === 'object') b.line = line
  }
  checkAdditionalNotes(count: number) {
    checkNotes(this.noteCount + count)
  }
  note(pitch: Pitch): Note {
    checkNotes(++this.noteCount)
    supported(
      /^[A-G]$/.test(pitch.step) &&
        Number.isInteger(pitch.alter) &&
        Math.abs(pitch.alter) <= 2 &&
        Number.isInteger(pitch.octave) &&
        pitch.octave >= 0 &&
        pitch.octave <= 9,
      '音高超出支持范围',
    )
    return { id: this.next++, pitch: pitch as Note['pitch'], head: 'normal', accidental: 'Auto' }
  }
  private createEvent(kind: Event['kind'], duration?: Duration): Event {
    checkEvents(++this.eventCount)
    return { id: this.next++, kind, duration, hidden: false, before: [], after: [] }
  }
  grace(note: Note, duration = { unit: 8, dots: 0 }) {
    return this.createEvent({ Chord: [note] }, duration)
  }
  event(i: number, v: Voice, kind: Event['kind'], d?: Duration) {
    const e = this.createEvent(kind, d)
    ;(this.bar(i).voices[v.id] ??= []).push({ Event: e })
    return e
  }
  triplet(i: number, v: Voice, bracket?: boolean) {
    const seq = this.bar(i).voices[v.id]
    const children = seq.splice(-3)
    check(children.length === 3, '三连音需要三个音符')
    const unit = tripletUnit(children[0])
    supported(
      unit && children.every(c => tripletUnit(c) === unit),
      '暂不支持不等长或附点三连音',
    )
    seq.push({ Tuplet: { id: this.next++, actual: 3, normal: 2, unit, bracket, children } })
  }
  point(v: Voice, e: Event, name: string, args: string[] = []) {
    const after = ['breath', 'caesura', 'pedalUp'].includes(name)
    this.mark({
      Point: {
        name,
        args,
        scope: tempoNames.includes(name) ? 'Global' : { Voice: v.id },
        anchor: after ? { After: e.id } : { Before: e.id },
      },
    })
  }
  span(name: string, start: Event, end: Event) {
    if (name === 'slur' || name === 'phrase') {
      const valid = (e: Event) => e.kind === 'Rhythm' || notes(e).length > 0
      check(start !== end && valid(start) && valid(end), '弧线需要两个不同的音符或节奏符头作为端点')
    }
    this.mark({ Range: { name, start: start.id, end: end.id, args: [] } })
  }
  mark(kind: Mark) {
    this.music.marks.push({ id: this.next++, kind })
  }
  lyric(e: Event, verse: number, text: string) {
    check(Number.isInteger(verse) && verse > 0 && verse <= 65535 && text.trim(), '歌词段号或内容无效')
    const lyric: Lyric = { start: e.id, verse, text }
    this.mark({ Lyric: lyric })
    return lyric
  }
  finish(): Score {
    const m = this.music
    fifths(m.key)
    check(m.measures.length && m.measures.every((b) => Object.keys(b.voices).length), '没有可读的乐谱或存在空小节')
    for (const b of m.boundaries.slice(1, -1)) if (b.line === 'Omitted') b.line = 'Single'
    if (this.tempo) {
      const first = firstEvent(m)
      check(first && /^\d+$/.test(this.tempo) && +this.tempo > 0 && +this.tempo <= 65535, '无效曲首速度')
      this.mark({
        Point: {
          scope: 'Global',
          anchor: { Before: first.id },
          name: 'tempo',
          args: this.tempoUnit === '4' ? [this.tempo] : [this.tempo, 'unit=' + this.tempoUnit],
        },
      })
    }
    if (this.expression) {
      const first = firstEvent(m)
      const voice = m.parts.flatMap((p) => p.voices).find((v) => m.measures[0].voices[v.id]?.length)
      if (first && voice) this.point(voice, first, 'text', [this.expression])
    }
    const occupied = new Set<string>()
    const adjacent = new Map<number, number>()
    const previous = new Map<number, Event>()
    for (const bar of m.measures)
      for (const [id, seq] of Object.entries(bar.voices)) {
        for (const { Event: e } of events(seq, true)) {
          const prev = previous.get(+id)
          if (prev) for (const n of notes(prev)) adjacent.set(n.id, e.id)
          previous.set(+id, e)
        }
      }
    const destinations = new Map<number, number>()
    for (const bar of m.measures)
      for (const seq of Object.values(bar.voices))
        for (const { Event: e } of events(seq, true)) for (const n of notes(e)) destinations.set(n.id, e.id)
    for (const { kind } of m.marks)
      if ('Tie' in kind)
        check(adjacent.get(kind.Tie.from) === destinations.get(kind.Tie.to), '延音线必须连接相邻同音')
    for (const { kind } of m.marks)
      if ('Lyric' in kind) {
        const key = kind.Lyric.start + ':' + kind.Lyric.verse
        check(!occupied.has(key), '同一音符重复填写同段歌词')
        occupied.add(key)
      }
    for (const bar of m.measures)
      for (const seq of Object.values(bar.voices))
        check(
          seq.length === 1 || seq.every((n) => !('Event' in n) || n.Event.kind !== 'BarRest'),
          '整小节休止须独占声部小节',
        )
    return this.score
  }
}
