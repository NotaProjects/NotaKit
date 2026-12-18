import { supported } from './diagnostics.js'

export type FontRole = 'title' | 'subtitle' | 'credit' | 'lyric' | 'note' | 'expression' | 'keyMeter'
export type PrintFont = { family?: string; size?: string; bold?: boolean; italic?: boolean }
export type PrintFonts = Partial<Record<FontRole, PrintFont>>
export type Paper = 'A3' | 'A4' | 'A5' | 'B5' | 'Letter' | { Custom: [string, string] }
export interface PageOptions {
  paper?: Paper
  landscape?: boolean
  /** 顺序为上、右、下、左，单位 mm。 */
  margins?: [string, string, string, string]
}

export interface NotaScore {
  view: 'Staff' | 'Jianpu' | 'Mixed' | 'Single'
  print: PageOptions & { fonts?: PrintFonts; hide: string[]; width?: string | null; bar_numbers?: 'system' | 'off' | { every: number }; lines?: 'auto' | 'phrase' | { fixed: number }; line_gap?: string | null }
  title?: string | null
  subtitle?: string | null
  composer?: string | null
  lyricist?: string | null
  arranger?: string | null
  credit?: string | null
  body: { Music: object } | { Symbols: unknown[] }
}

export function validFamily(name: string) {
  return name.length <= 160 && !/[^\p{L}\p{N} _.,()·-]/u.test(name) && name.split(',').every(part => part.trim())
}

export type Pitch = { step: string; alter: number; octave: number }
export type Note = {
  id: number
  pitch: Pitch & { step: 'A' | 'B' | 'C' | 'D' | 'E' | 'F' | 'G' }
  head: 'normal' | 'x' | 'plus' | 'circleX' | 'diamond' | 'triangle' | 'square' | 'slash' | 'slashDiamond'
  accidental: string
}
export type Duration = { unit: number; dots: number }
export type Event = {
  id: number
  kind: 'Rest' | 'Rhythm' | 'Skip' | 'BarRest' | { Chord: Note[] }
  duration?: Duration
  hidden: boolean
  staff?: number
  before: Event[]
  after: Event[]
}
export type Meter = 'none' | 'free' | { fixed: { groups: number[]; unit: number } }
export type Line =
  'Omitted' | 'Single' | 'Double' | 'Final' | 'Hidden' | 'Dashed' | { Repeat: { start: boolean; end?: number } }
export type Voice = { id: number; name: string; staff: number }
export type Part = {
  id: number
  name: string
  staves: { id: number; name: string; clef: string }[]
  voices: Voice[]
}
type Single = { Event: Event }
type Node = Single | { Tuplet: { id: number; actual: number; normal: number; unit: number; bracket?: boolean | null; children: Node[] } }
// 内层三个等长音折合成外层的一个音。
export function tripletUnit(node: Node) {
  if ('Event' in node) return !node.Event.duration?.dots ? node.Event.duration?.unit : undefined
  return node.Tuplet?.unit / 2
}
type TripletPosition = { triplet: number; bracket?: boolean | null }
type TimedEvent = Single & TripletPosition & { outer?: TripletPosition }

export function* events(seq: Node[], nested = false, outer?: TripletPosition): Generator<TimedEvent> {
  for (const node of seq) {
    if ('Event' in node) {
      yield { ...node, triplet: 0 }
      continue
    }
    const t = node.Tuplet
    supported(
      t && t.actual === 3 && t.normal === 2 && t.children.length === 3 &&
        t.children.every(c => tripletUnit(c) === t.unit),
      '暂不支持该连音组或震音组',
    )
    for (const [i, c] of t.children.entries()) {
      const position = { triplet: i + 1, bracket: i === 0 ? t.bracket : undefined }
      if ('Event' in c) yield { ...c, ...position, outer }
      else {
        supported(nested && !outer, '暂不支持该嵌套连音组')
        yield* events([c], true, position)
      }
    }
  }
}
export type Bar = {
  id: number
  pickup: boolean
  cancel: boolean
  number?: string
  key?: string
  meter?: Meter
  voices: Record<number, Node[]>
}

export type Fraction = { num: number; den: number }
export type Point = {
  name: string
  args: string[]
  scope: 'Global' | { Voice: number } | { Staff: number }
  anchor: { Before: number } | { After: number } | { Fixed: [number, Fraction] }
}
export type Span = { name: string; start: number; end: number; args: string[] }
export type Lyric = { start: number; verse: number; text: string; end?: number; position?: string }
export type Mark =
  | { Navigation: { name: string; anchor: { End: number } | { Start: number } | { Fixed: [number, Fraction] } } }
  | { Ending: { start: number; end: number; passes: number[] } }
  | { Point: Point }
  | { Lyric: Lyric }
  | { Finger: { note: number; text: string } }
  | { Tie: { from: number; to: number } }
  | { Range: { name: string; start: number; end: number; args: string[] } }
export type Music = {
  key: string
  meter: Meter
  parts: Part[]
  measures: Bar[]
  boundaries: { id: number; line: Line; flow: 'Auto' | 'Line' | 'Page' }[]
  marks: { id: number; kind: Mark }[]
  groups: { id: number; kind: 'MultiRest' | 'RepeatBars'; start: number; end: number; voice: number }[]
  staff_groups: { id: number; staves: number[]; brace: boolean }[]
}
export type Score = NotaScore & { body: { Music: Music } }

export function notes(e: Event) {
  return typeof e.kind === 'object' ? e.kind.Chord : []
}

export function firstEvent(m: Music) {
  for (const p of m.parts)
    for (const v of p.voices) {
      const first = events(m.measures[0].voices[v.id] ?? [], true).next().value
      if (first) return first.Event
    }
}
