// 快照只用于读取。草稿保留 WASM 输出的原始 JSON，避免大分数经 JS 舍入。
import type { Fraction, Music } from '../engine/music'
export type { Fraction, Tone, Meter, Line, Boundary, Voice, EventData, Bar, Anchor, Music } from '../engine/music'
export const value = (f?: Fraction | null) => (f ? f.num / f.den : 0)
interface Signatures {
  key?: number
  meter?: number
  next_key?: number
  next_meter?: number
  fifths: number
  clefs: Record<number, number>
  references: Record<number, number>
}
export interface Snapshot {
  contexts: {
    header: Signatures
    bars: Record<number, Signatures>
    changes: Record<number, { staff: number; measure: number; beat: Fraction; event: number | null; clef: string }>
    active: Record<number, number>
    after: Record<number, number>
    references: Record<number, number>
    tops: Record<number, number>
    change_tops: Record<number, number>
  }
  staff_order: number[]
  score: import('../engine/input').ScoreHeader & {
    view: 'Mixed' | 'Staff' | 'Jianpu' | 'Single'
    print: import('../engine/input').NotaScore['print']
    body: { Music?: Music; Symbols?: { id: number; args: string[] }[] }
  }
  selection: { events: number[]; mark?: number; group?: number; note?: number; voice?: number; measure?: number }
  timing: {
    events: Record<number, { start?: Fraction; length?: Fraction }>
    capacities: Record<number, Fraction>
    totals: Record<number, Record<number, Fraction>>
    tuplets: Record<number, { written: Fraction; target: Fraction }>
    issues: { kind: string; measure: number; voice: number; message: string }[]
  }
  undo: boolean
  redo: boolean
}
export interface EditResult {
  changed: boolean
  warnings: string[]
  selection: Snapshot['selection']
}

export type Command = { type: string; [k: string]: unknown }
