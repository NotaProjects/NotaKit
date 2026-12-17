import type { Timeline } from './timeline'
import { value, type Snapshot } from '../core/snapshot'
import { meter } from './types'

export const beatIssues = (tl: Timeline) => tl.issues
export function readIssues(tl: Timeline, timing: Snapshot['timing']) {
  return timing.issues
    .filter((i) => ['Underfull', 'Overfull'].includes(i.kind))
    .map(({ measure, voice }) => {
      const measureIndex = tl.bars.findIndex((b) => b.id === measure)
      const bar = tl.bars[measureIndex]
      const unit = meter(bar.time)?.unit ?? 4
      const ids = bar.items.filter((t) => t.voice === voice).map((t) => t.note.id)
      return {
        measureIndex,
        unit,
        voice,
        ids: ids.length ? ids : [measure],
        want: value(timing.capacities[measure]) * unit,
        got: value(timing.totals[measure]?.[voice]) * unit,
      }
    })
}
