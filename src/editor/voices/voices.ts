import type { Fragment } from '../../engine/layout'
import type { Target } from '../interaction/geometry'

// 同一谱表合并绘制的多小节休止有一个点击框，但每个声部有自己的事件。
export function activeVoice(fragment: Fragment, notes: Target[], lane?: string) {
  const { items, bars } = fragment.timeline
  if (fragment.timeline.voices.size < 2) return { targets: notes, issues: fragment.issues }
  const seen = new Set(notes.map(t => t.id))
  const shared = new Map<number, number[]>()
  for (const t of items) {
    if (t.note.kind !== 'multiRest' || seen.has(t.note.id)) continue
    const other = bars[t.bar].items.find(
      e => e.staffId === t.staffId && e.note.kind === 'multiRest' && e.note.count === t.note.count && seen.has(e.note.id)
    )
    if (other) {
      const id = other.note.id
      shared.set(id, [...(shared.get(id) ?? []), t.note.id])
    }
  }
  if (!lane) {
    for (const t of notes) t.shared = shared.get(t.id)
    return { targets: notes, issues: fragment.issues }
  }
  const voice = fragment.timeline.voices.get(lane)
  const ids = new Set(items.filter(t => t.voice === voice).map(t => t.note.id))
  const targets = notes.filter(t => {
    const alias = shared.get(t.id)?.find(id => ids.has(id))
    if (alias !== undefined) {
      t.id = alias
      t.box.dataset.note = t.group.dataset.note = String(alias)
    }
    if ((t.measure && t.voice===voice) || ids.has(t.id)) return true
    t.box.remove()
    t.group.classList.add('inactive-voice')
    return false
  })
  return { targets, issues: fragment.issues.filter(issue => issue.voice === voice) }
}
