import type { Score } from '../../core/score'
import type { Command } from '../../core/snapshot'
import { point, remove, update } from '../../core/commands'
import { meter, type Header, type Clef } from '../../notation/types'

import type { Signature, ToolPage } from '../controls/toolbar/toolPage'

export function localSettings(score: Score, page: Omit<ToolPage, 'kind'>) {
  const { at, staff, mark } = page
  const tl = score.timeline
  const item = at === undefined ? undefined : tl.items[at]
  const index = page.bar ?? item?.bar
  const bar = index === undefined ? undefined : tl.bars[index]
  const part = staff !== undefined ? tl.parts.find(p => p.name === staff) : tl.parts[0]
  const until = (field: 'key' | 'time') => {
    const next = score.snapshot.score.body.Music?.measures.findIndex((m, i) =>
      i > (index ?? -1) && !!(field === 'key' ? m.key : m.meter))
    return next === undefined || next < 0 ? undefined : next
  }
  if (index === undefined || !bar) {
    return { until, header: { ...score.notation.header, clef: part?.clef ?? tl.header.clef } }
  }
  const measure = score.snapshot.score.body.Music!.measures[index]
  const change = tl.clefs.find(c => c.id === mark)
  const clef: Clef | undefined = change?.clef ?? item?.clef ?? part?.clef
  const header: Header = { key: bar.key, time: bar.time, clef }
  return {
    header, until, bar: index, cancel: measure.cancel,
    changed: (field: Signature) => field === 'clef'
      ? !!change || !!item?.marks.some(m => m.name === 'toClef')
      : field === 'key' ? !!measure.key : !!measure.meter,
  }
}

export function changeSignature(score: Score, page: Omit<ToolPage, 'kind'>, field: Signature, value: string, cancel = false): Command {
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
    const id = item.marks.find((m) => m.name === 'toClef')?.id
    return !value && id ? remove(id) : point(item, 'toClef', [value], id)
  }
  const part = staff !== undefined ? tl.parts.find((p) => p.name === staff) : tl.parts[0]
  if (measure && part) return update(undefined, { Point: {
    name: 'toClef', scope: { Staff: part.id }, anchor: { Start: measure }, args: [value],
  } })
  return { type: 'setClef', staff: part?.id, clef: value[0].toUpperCase() + value.slice(1) }
}
