import type { Score } from '../../core/score'
import type { Command } from '../../core/snapshot'
import { remove, update } from '../../core/commands'
import { meter, type Header, type Clef } from '../../notation/types'

export type Signature = 'key' | 'time' | 'clef'
export interface ScoreTarget {
  before?: boolean
  at?: number
  mark?: number
  bar?: number
  staff?: string
}

export function localSettings(score: Score, page: ScoreTarget) {
  const { at, staff, mark } = page
  const tl = score.timeline
  const item = at === undefined ? undefined : tl.items[at]
  const index = page.bar ?? item?.bar
  const bar = index === undefined ? undefined : tl.bars[index]
  const part = staff !== undefined ? tl.parts.find(p => p.name === staff) : tl.parts[0]
  const signatures = bar?.signatures ?? score.snapshot.contexts.header
  const until = (field: 'key' | 'time') => {
    const next = field === 'key' ? signatures.next_key : signatures.next_meter
    return next ? tl.barIndex.get(next) : undefined
  }
  if (index === undefined || !bar) {
    return { until, header: { ...score.notation.header, clef: part?.clef ?? tl.header.clef } }
  }
  const measure = score.snapshot.score.body.Music!.measures[index]
  const change = tl.clefs.find(c => c.id === mark)
  const start = part && tl.clefs.find(c => c.id === signatures.clefs[part.id])
  const clef: Clef | undefined = change?.clef ?? item?.clef ?? start?.clef ?? part?.clef
  const header: Header = { key: bar.key, time: bar.time, clef }
  return {
    header, until, bar: index, cancel: measure.cancel,
    changed: (field: Signature) => field === 'clef'
      ? !!change || !!item && tl.clefs.some(c => c.at === at && c.staff === item.staffId)
      : field === 'key' ? !!measure.key : !!measure.meter,
  }
}

export function changeSignature(score: Score, page: ScoreTarget, field: Signature, value: string, cancel = false): Command {
  const { at, staff, mark } = page
  const tl = score.timeline
  const item = at === undefined ? undefined : tl.items[at]
  const index = page.bar ?? item?.bar
  const measure = index === undefined ? undefined : tl.bars[index]?.id
  if (field === 'key') return value ? { type: 'setKey', measure, key: value, cancel } : { type: 'clearKey', measure }
  if (field === 'time') {
    if (!value && measure) return { type: 'clearMeter', measure }
    const fixed = meter(value)
    return {
      type: 'setMeter',
      measure,
      meter: fixed ? { fixed: { groups: fixed.groups, unit: fixed.unit } } : value || 'none',
    }
  }
  const original = score.snapshot.score.body.Music?.marks.find(m => m.id === mark)?.kind.Point
  if (original?.name === 'toClef' && mark !== undefined) {
    return value ? update(mark, { Point: { ...original, args: [value] } }) : remove(mark)
  }
  if (item) {
    const id = tl.clefs.find(c => c.at === at && c.staff === item.staffId)?.id
    return !value && id ? remove(id) : update(id, { Point: {
      name: 'toClef', scope: { Staff: item.staffId }, anchor: { Before: item.note.id }, args: [value],
    } })
  }
  const part = staff !== undefined ? tl.parts.find((p) => p.name === staff) : tl.parts[0]
  if (measure && part) return update(undefined, { Point: {
    name: 'toClef', scope: { Staff: part.id }, anchor: { Start: measure }, args: [value],
  } })
  return { type: 'setClef', staff: part?.id, clef: value[0].toUpperCase() + value.slice(1) }
}
