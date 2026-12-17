import type { Timeline } from '../notation/timeline'
import type { Snapshot } from './snapshot'
import type { EventKind, Notation, Sign } from '../notation/types'

export const steps = ['C', 'D', 'E', 'F', 'G', 'A', 'B'] as const
export type Step = (typeof steps)[number]
export type Notehead = 'normal' | 'x' | 'plus' | 'circleX' | 'diamond' | 'triangle' | 'square' | 'slash' | 'slashDiamond'
export type Pitch = {
  id?: number
  head?: Notehead
  accidental?: string
  step: Step
  octave: number
  alter: number
  natural?: boolean
  tie?: boolean
}
export const durations = ['64th', '32nd', '16th', 'eighth', 'quarter', 'half', 'whole'] as const
// 调整附点六十四分音符可能需要补一个 128 分休止符。
export const allDurations = ['128th', ...durations] as const
export type Duration = (typeof allDurations)[number]
export const dynamics = [
  'pppp',
  'ppp',
  'pp',
  'p',
  'mp',
  'mf',
  'f',
  'ff',
  'fff',
  'ffff',
  'sf',
  'sfz',
  'sffz',
  'fp',
  'fz',
  'rfz',
] as const
export interface Beat {
  id: number
  pitches: Pitch[] // 空数组表示休止
  duration: Duration
  dotted: boolean
  hidden?: boolean
  doubleDot?: boolean
  lyrics: string[]
  kind?: EventKind
  count?: number
  tie?: boolean
  before?: Sign[]
  after?: Sign[]
  dynamic?: (typeof dynamics)[number]
}

// 界面的只读快照。修改通过 Session.apply 送回 Rust，以 ID 指定对象。
export interface Score {
  clef: 'G' | 'F'
  fifths: number
  beats: number
  notation: Notation
  notes: Beat[]
  timeline: Timeline
  snapshot: Snapshot
  source: string
  order: number[]
  sourceError?: string
  orderError?: string
}

export const quarter = 32
export const unitOf = (d: Duration) => 128 >> allDurations.indexOf(d)
export const bars = (s: Score) => s.timeline.bars.map((b) => b.items.map((t) => t.note))
