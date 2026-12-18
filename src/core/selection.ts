import type { Tuplets } from '../notation/tuplets'
import type { Session } from '@engine/nota_wasm'
import type { State } from './edit'
import type { Beat, Score } from './score'

export function selection({ selected, extent = selected, picks }: State) {
  const a = Math.min(selected, extent),
    b = Math.max(selected, extent)
  const indices = picks ?? Array.from({ length: a < 0 ? 0 : b - a + 1 }, (_, i) => a + i)
  const first = indices[0] ?? -1,
    last = indices.at(-1) ?? -1
  return {
    first,
    last,
    indices,
    count: indices.length,
    contiguous: !indices.length || last - first + 1 === indices.length,
  }
}

// 整小节作答空没有书写时值，选中它时保留当前录入时值。
export function selectedRhythm(state: State, note?: Beat, keep = false) {
  if (keep || note?.kind === 'blankBar') return { duration: state.duration, dotted: state.dotted }
  return { duration: note?.duration ?? state.duration, dotted: note?.dotted ?? false }
}

// 不连续选区按谱码排序，保留最后一次点选的音作为操作焦点。
export function pickNotes(state: State, selection: number[], focus = selection.at(-1) ?? -1): State {
  const picks = [...new Set(selection)].sort((a, b) => a - b)
  const selected = picks.includes(focus) ? focus : (picks.at(-1) ?? -1)
  const note = state.score.notes[selected]
  return {
    ...state,
    selected,
    entering: false,
    extent: undefined,
    picks: picks.length > 1 ? picks : undefined,
    ...selectedRhythm(state, note),
  }
}

export function between(from: number, to: number, allowed?: number[]) {
  const [a, b] = from < to ? [from, to] : [to, from]
  return allowed?.filter((i) => i >= a && i <= b) ?? Array.from({ length: b - a + 1 }, (_, i) => a + i)
}

export interface SelectionCapabilities {
  link: string | null
  linked: number | null
  tuplet: string | null
  tuplets: Tuplets
  grace: string | null
  afterGrace: string | null
  insertGrace: string | null
  split: string | null
  groupBars: { Ok: { start: number; end: number; voice: number } } | { Err: string }
  inputDuration: boolean
  maxDottedUnit: number
}

// 同一版本、同一组事件仅批量查询一次。面板、快捷键共享结果。
const cache = new WeakMap<Score, { ids: string; value: SelectionCapabilities }>()

export function capabilities(session: Session, score: Score, events: number[]) {
  const ids = events.join(',')
  const current = cache.get(score)
  if (current?.ids === ids) return current.value
  const value: SelectionCapabilities = JSON.parse(session.capabilities(Uint32Array.from(events)))
  cache.set(score, { ids, value })
  return value
}
