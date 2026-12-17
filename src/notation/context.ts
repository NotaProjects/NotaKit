import type { Score } from '../core/score'
import { fifthsOf, topSteps } from './types'

export function contextAt(s: Score, index: number, measure?: number, voice?: number) {
  const tl = s.timeline
  const bar = tl.bars.findIndex((b) => b.id === measure)
  const event = bar >= 0 ? undefined : tl.items[index < 0 ? s.notes.length - 1 : index]
  const lane = Array.from(tl.voices).find(([, id]) => id === voice)?.[0]
  const staff = tl.parts.find((s) => lane && s.lanes.includes(lane))
  const change = bar < 0 ? undefined : [...tl.clefs].reverse().find(
    c => c.staff === (staff ?? tl.parts[0])?.id && (c.bar < bar || (c.bar === bar && c.beat === 0))
  )
  const clef = event?.clef ?? change?.clef ?? staff?.clef ?? tl.header.clef ?? 'treble'
  return {
    fifths: bar >= 0 ? fifthsOf(tl.bars[bar].key) : (event?.fifths ?? s.fifths),
    top: topSteps[clef],
    bar: bar >= 0 ? bar : (event?.bar ?? 0),
  }
}
