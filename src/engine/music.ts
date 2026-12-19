type Notehead = 'normal' | 'x' | 'plus' | 'circleX' | 'diamond' | 'triangle' | 'square' | 'slash' | 'slashDiamond'
type Pitch = { step: 'C' | 'D' | 'E' | 'F' | 'G' | 'A' | 'B'; octave: number; alter: number }
export interface Fraction {
  num: number
  den: number
}
export type Meter = 'none' | 'free' | { fixed: { groups: number[]; unit: number } }
export type Line =
  'Single' | 'Double' | 'Final' | 'Omitted' | 'Hidden' | 'Dashed' | { Repeat: { start: boolean; end?: number | null } }
export interface Boundary {
  id: number
  line: Line
  flow: 'Auto' | 'Line' | 'Page'
}
export interface Voice {
  instrument?: string
  id: number
  name: string
  staff: number
}
interface Staff {
  id: number
  name: string
  clef: string
}
interface Part {
  instrument?: string
  name: string
  id: number
  staves: Staff[]
  voices: Voice[]
}
export interface Tone {
  id: number
  pitch: Pitch
  head: Notehead
  accidental: string
}
export interface EventData {
  id: number
  kind: 'Rest' | 'Rhythm' | 'Blank' | 'Skip' | 'BarRest' | 'BlankBar' | 'RepeatBar' | 'RepeatBeat' | { Chord: Tone[] }
  duration?: { unit: number; dots: number } | null
  staff?: number | null
  hidden: boolean
  before: EventData[]
  after: EventData[]
}
type Node =
  | { Event: EventData }
  | { Tuplet: { id: number; actual: number; normal: number; unit: number; bracket?: boolean | null; children: Node[] } }
  | { Tremolo: { id: number; strokes: number; events: EventData[] } }
export interface Bar {
  id: number
  meter?: Meter | null
  key?: string | null
  number?: string | null
  pickup: boolean
  cancel: boolean
  voices: Record<number, Node[]>
}
export type Anchor = { Before?: number; After?: number; Fixed?: [number, Fraction]; Start?: number; End?: number }
interface Point {
  name: string
  args: string[]
  anchor: Anchor
  scope: { Staff?: number; Voice?: number } | 'Global'
}
interface Navigation {
  name: string
  anchor: Anchor
  label?: string | null
  target?: number | null
  coda?: number | null
}
interface Relation {
  Point?: Point
  Navigation?: Navigation
  Tie?: { from: number; to: number }
  Finger?: { note: number; text: string }
  Lyric?: { start: number; end?: number | null; verse: number; text: string; position?: string | null }
  Range?: { name: string; start: number; end: number; args: string[] }
  Ending?: { start: number; end: number; passes: number[] }
}
export interface Music {
  key: string
  meter: Meter
  parts: Part[]
  staff_groups: { id: number; brace: boolean; staves: number[] }[]
  measures: Bar[]
  boundaries: Boundary[]
  groups: { id: number; kind: 'MultiRest' | 'RepeatBars'; start: number; end: number; voice: number }[]
  marks: { id: number; kind: Relation }[]
}
