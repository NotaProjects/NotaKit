import type { Item, Timeline } from './timeline'
import { dynamics, type Beat } from '../core/score'
import type { Music } from '../core/snapshot'
import type { Sign } from './types'

export function annotate({ bars, items, ranges }: Timeline, m: Music) {
  const byId = new Map(items.map((t) => [t.note.id, t]))
  const pitches = new Map(items.flatMap((t) => t.note.pitches.map((p) => [p.id!, { p, t }] as const)))
  function attach(t: Item | undefined, mark: Sign, after = false) {
    if (!t) return
    t.marks.push(mark)
    t.note[after ? 'after' : 'before']!.push(mark)
    if (dynamics.some((d) => d === mark.name)) t.note.dynamic = mark.name as Beat['dynamic']
  }
  let keyAt: number | undefined, timeAt: number | undefined
  for (const [i, b] of bars.entries()) {
    const bar = m.measures[i],
      first = b.items[0]
    if (bar.key) {
      keyAt = first?.index
      attach(first, { name: 'toKey', args: bar.cancel ? [bar.key, 'cancel=true'] : [bar.key] })
    }
    if (bar.meter) {
      timeAt = first?.index
      attach(first, { name: 'toTime', args: [b.time ?? ''] })
    }
    b.keyAt = keyAt
    b.timeAt = timeAt
  }
  for (const { id, kind: k } of m.marks) {
    if (k.Point || k.Navigation) {
      const { anchor: a, name } = (k.Point ?? k.Navigation)!
      const args = k.Point?.args ?? (k.Navigation?.label ? [k.Navigation.label] : [])
      const t =
        a.Before || a.After
          ? byId.get((a.Before ?? a.After)!)
          : bars.find((b) => b.id === (a.Start ?? a.End))?.items.at(a.End ? -1 : 0)
      attach(t, { id, name, args }, !!a.After || !!a.End)
    }
    if (k.Range) {
      const { start, end, name, args } = k.Range
      ranges.push({ first: byId.get(start)!.index, last: byId.get(end)!.index, mark: { id, name, args } })
    }
    if (k.Lyric) {
      const { start, verse, text } = k.Lyric
      const t = byId.get(start)!
      t.note.lyrics[verse - 1] = text
      attach(t, { id, name: 'lyric', args: [text] })
    }
    if (k.Finger) attach(pitches.get(k.Finger.note)?.t, { id, name: 'finger', args: [k.Finger.text] })
    if (k.Tie) {
      const { p, t } = pitches.get(k.Tie.from)!
      p.tie = true
      attach(t, { id, name: 'tie', args: [] })
    }
  }
  for (const g of m.groups) {
    const first = bars.findIndex((b) => b.id === g.start),
      last = bars.findIndex((b) => b.id === g.end)
    const t = bars[first].items.find((t) => t.voice === g.voice)!
    t.note.kind = g.kind === 'MultiRest' ? 'multiRest' : 'repeatBars'
    t.note.count = last - first + 1
    attach(t, { id: g.id, name: t.note.kind, args: [String(t.note.count)] })
  }
  for (const r of ranges) {
    for (let i = r.first; i <= r.last; i++) items[i].ranges.push(r)
  }
}
