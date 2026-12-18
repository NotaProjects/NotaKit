import { type Beat, type Score, allDurations } from '../core/score'
import { type Sign, type Clef, type Header, meter, type Display } from './types'
import { resolveClefs, type ClefChange } from './staffClefs'
import { annotate } from './annotations'
import { type Meter, type Snapshot, type EventData, type Boundary, value } from '../core/snapshot'
import { readIssues } from './beatIssues'
import type { BeatIssue } from '../engine/layout'

export interface Item {
  note: Beat
  index: number
  bar: number
  at: number
  duration: number
  grace?: boolean
  lane: string
  voice: number
  staff: string
  staffId: number
  owner: string
  ownerId: number
  clef: Clef
  fifths: number
  marks: Sign[]
  ranges: Range[]
}
export interface Range {
  mark: Sign
  first: number
  last: number
  bracket?: boolean | null
  unit?: number
}
export interface Measure {
  id: number
  items: Item[]
  time?: string
  key: string
  signatures: Snapshot['contexts']['header']
  length: number
  pickup?: boolean
  left: Boundary
  right: Boundary
}
export interface Part {
  id: number
  name: string
  clef: Clef
  lanes: string[]
}
export interface Timeline {
  clefs: ClefChange[]
  bars: Measure[]
  items: Item[]
  parts: Part[]
  ranges: Range[]
  header: Header
  issues: BeatIssue[]
  voices: Map<string, number>
  byId: Map<number, Item>
  barIndex: Map<number, number>
  lanes: Map<string, number[]>
}

export const timeline = (s: Score) => s.timeline
const timeName = (m?: Meter) =>
  !m || m === 'none' ? undefined : m === 'free' ? m : m.fixed.groups.join('+') + '/' + m.fixed.unit
const toClef = (name: string) => name.toLowerCase() as Clef
function beat(e: EventData): Beat {
  const kind = e.kind
  const dots = e.duration?.dots ?? 0
  const unit = e.duration?.unit ?? 1
  const pitches =
    typeof kind === 'string'
      ? []
      : kind.Chord.map(({ id, pitch, accidental, head }) => ({
          ...pitch,
          id,
          accidental,
          head,
          natural: accidental === 'Force' && !pitch.alter,
        }))
  return {
    id: e.id,
    pitches,
    duration: allDurations[7 - Math.log2(unit)],
    dotted: dots > 0,
    hidden: e.hidden,
    doubleDot: dots === 2,
    lyrics: [],
    before: [],
    after: [],
    kind:
      typeof kind === 'string' && kind !== 'Rest'
        ? ((kind[0].toLowerCase() + kind.slice(1)) as Beat['kind'])
        : undefined,
  }
}

// 只按声部顺序建立供命中与面板读取的索引。拍位、诊断和连音容量来自 Rust。
export function project(snapshot: Snapshot, source: string, order: number[]): Score {
  const { score, timing, contexts } = snapshot
  const { Music: m, Symbols: symbols } = score.body
  const staves = m?.parts.flatMap((p) => p.staves) ?? []
  const parts = snapshot.staff_order
    .map((id) => staves.find((s) => s.id === id)!)
    .map((p) => ({ id: p.id, name: p.name, clef: toClef(p.clef), lanes: [] as string[] }))
  const header: Header = {
    view: score.view.toLowerCase() as Display,
    key: m?.key ?? 'C',
    time: timeName(m?.meter),
    clef: parts[0]?.clef ?? 'treble',
    width: score.print.width ?? undefined,
    lineGap: score.print.line_gap ?? undefined,
    hide: score.print.hide.length ? '(' + score.print.hide.join(',') + ')' : undefined,
  }
  const measures = new Map(m?.measures.map(b => [b.id, b]))
  const bars: Measure[] =
    m?.measures.map((bar, i) => {
      const signatures = contexts.bars[bar.id]
      const key = signatures.key ? measures.get(signatures.key)!.key! : header.key!
      const time = signatures.meter ? timeName(measures.get(signatures.meter)!.meter!) : header.time
      return {
        signatures,
        id: bar.id,
        items: [],
        key,
        time,
        pickup: bar.pickup,
        length: 128 * Math.max(0, ...Object.values(timing.totals[bar.id] ?? {}).map(value)),
        left: m.boundaries[i],
        right: m.boundaries[i + 1],
      }
    }) ?? []
  const items: Item[] = [],
    ranges: Range[] = []
  const tl: Timeline = {
    clefs: [], items, bars, parts, ranges, header, issues: [], voices: new Map(),
    byId: new Map(), barIndex: new Map(bars.map((bar, i) => [bar.id, i])), lanes: new Map(),
  }
  if (m)
    for (const voice of m.parts.flatMap((p) => p.voices)) {
      const part = parts.find((p) => p.id === voice.staff)!
      const base = part.name + '/' + voice.name
      // 结构化谱允许未命名声部，显示名相同时仍须分别选中。
      let lane = base
      while (tl.voices.has(lane)) lane += '·' + voice.id
      part.lanes.push(lane)
      tl.voices.set(lane, voice.id)
      const indices: number[] = []
      tl.lanes.set(lane, indices)
      for (const [i, b] of m.measures.entries()) {
        const bar = bars[i]
        const add = (e: EventData, grace = false) => {
          e.before.forEach(child => add(child, true))
          const stamp = timing.events[e.id]
          const staff = parts.find((p) => p.id === e.staff) ?? part
          const note = beat(e)
          const entry: Item = {
            note,
            index: items.length,
            grace,
            bar: i,
            at: value(stamp?.start) * 128,
            duration: value(stamp?.length) * 128,
            lane,
            voice: voice.id,
            owner: part.name,
            ownerId: part.id,
            staff: staff.name,
            staffId: staff.id,
            clef: toClef(contexts.changes[contexts.active[e.id]]?.clef ?? staff.clef),
            fifths: bar.signatures.fifths,
            marks: [],
            ranges: [],
          }
          items.push(entry)
          tl.byId.set(e.id, entry)
          indices.push(entry.index)
          bar.items.push(entry)
          e.after.forEach(child => add(child, true))
        }
        const walk = (nodes: (typeof b.voices)[number]) => {
          for (const node of nodes) {
            const first = items.length
            if ('Event' in node) add(node.Event)
            if ('Tremolo' in node) {
              const { events, id, strokes } = node.Tremolo
              events.forEach(e => add(e))
              ranges.push({ first, last: items.length - 1, mark: { id, name: 'tremolo', args: [String(strokes)] } })
            }
            if ('Tuplet' in node) {
              const { id, actual, normal, unit, children } = node.Tuplet
              walk(children)
              ranges.push({
                first,
                last: items.length - 1,
                unit,
                bracket: node.Tuplet.bracket,
                mark: { id, name: 'tuplet', args: [String(actual), String(normal)] },
              })
            }
          }
        }
        walk(b.voices[voice.id] ?? [])
      }
    }
  if (m) annotate(tl, m)
  if (m) resolveClefs(tl, contexts)
  tl.issues = readIssues(tl, timing)
  return {
    snapshot,
    timeline: tl,
    notation: {
      header,
      explicit: source.startsWith('['),
      tail: symbols?.map((s) => ({ name: 'symbol', args: s.args, id: s.id })) ?? [],
    },
    notes: items.map((t) => t.note),
    source,
    order,
    clef: header.clef === 'bass' ? 'F' : 'G',
    fifths: contexts.header.fifths,
    beats: meter(header.time)?.beats ?? 4,
  }
}
