// 快照只用于读取。草稿保留 WASM 输出的原始 JSON，避免大分数经 JS 舍入。
import type { Fraction, Music } from '../engine/music'
export type { Fraction, Meter, Line, Boundary, Voice, EventData, Bar, Anchor, Music } from '../engine/music'
export const value = (f?: Fraction | null) => (f ? f.num / f.den : 0)
export interface Snapshot {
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
export type Command = { type: string; [k: string]: unknown }
