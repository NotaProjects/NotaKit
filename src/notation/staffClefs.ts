import { value, type Snapshot } from '../core/snapshot'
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

export function resolveClefs(tl: Timeline, contexts: Snapshot['contexts']) {
  for (const [id, c] of Object.entries(contexts.changes)) {
    tl.clefs.push({
      id: Number(id), staff: c.staff, bar: tl.barIndex.get(c.measure)!, beat: value(c.beat) * 128,
      clef: c.clef.toLowerCase() as Clef, at: c.event ? tl.byId.get(c.event)?.index : undefined,
    })
  }
}
