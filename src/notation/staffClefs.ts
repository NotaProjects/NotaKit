import { value, type Music } from '../core/snapshot'
import type { Clef } from './types'
import type { Timeline } from './timeline'

export interface ClefChange {
  id: number
  staff: number
  bar: number
  beat: number
  clef: Clef
  at?: number
}

// 固定拍位的变更即使落在长音内或整行空小节中，也从该拍起生效。
export function resolveClefs(tl: Timeline, music: Music) {
  const events = new Map(tl.items.map(t => [t.note.id, t]))
  const indices = new Map(tl.bars.map((b, i) => [b.id, i]))
  for (const { id, kind } of music.marks) {
    const point = kind.Point
    if (point?.name !== 'toClef' || point.scope === 'Global' || !point.scope.Staff) continue
    const { Before, Fixed, Start } = point.anchor
    const event = Before && events.get(Before)
    const bar = event ? event.bar : indices.get((Fixed?.[0] ?? Start)!)
    if (bar === undefined) continue
    tl.clefs.push({
      id, bar, staff: point.scope.Staff, clef: point.args[0] as Clef,
      beat: event ? event.at : value(Fixed?.[1]) * 128,
      at: event ? event.index : undefined,
    })
  }
  tl.clefs.sort((a, b) => a.bar - b.bar || a.beat - b.beat)
  const active = new Map<number, ClefChange>()
  let cursor = 0
  for (const [i, bar] of tl.bars.entries()) {
    for (const t of [...bar.items].sort((a, b) => a.at - b.at)) {
      while (cursor < tl.clefs.length) {
        const change = tl.clefs[cursor]
        if (change.bar > i || (change.bar === i && change.beat > t.at)) break
        active.set(change.staff, change)
        cursor++
      }
      const previous = active.get(t.staffId)
      if (previous) t.clef = previous.clef
    }
  }
}
