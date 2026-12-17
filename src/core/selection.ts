import type { State } from './edit'
import type { Beat, Score } from './score'
import { timeline } from '../notation/timeline'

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

export function lanes(score: Score) {
  const map = new Map<string, number[]>([...score.timeline.voices.keys()].map((lane) => [lane, []]))
  for (const t of timeline(score).items) {
    const list = map.get(t.lane) ?? []
    list.push(t.index)
    map.set(t.lane, list)
  }
  return map
}

export function between(from: number, to: number, allowed?: number[]) {
  const [a, b] = from < to ? [from, to] : [to, from]
  return allowed?.filter((i) => i >= a && i <= b) ?? Array.from({ length: b - a + 1 }, (_, i) => a + i)
}

export function canLink(state: State) {
  const { first, last, count, contiguous } = selection(state)
  const end = count > 1 ? last : first + 1
  const { score } = state
  const endpoint = (note?: Beat) => note?.kind === 'rhythm' || !!note?.pitches.length
  if (!contiguous || !endpoint(score.notes[first]) || !endpoint(score.notes[end])) return false
  const { items } = timeline(score)
  return items.slice(first, end + 1).every((t) => t.lane === items[first].lane)
}
