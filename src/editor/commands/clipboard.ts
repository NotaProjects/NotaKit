import type { Editor } from '../../core/edit'
import type { Bar, Music } from '../../core/snapshot'

type Nodes = Bar['voices'][number]
type Marks = Music['marks']
export type MusicClip = { marks: Marks } & (
  { kind: 'measures'; measures: Bar[] } |
  { kind: 'events'; nodes: Nodes; voice: number }
)

// 只有全部声部都选全才按小节复制。侧栏的「本节」命令可直接传入小节号。
export function wholeBars(ed: Editor, bar?: number) {
  const { bars, items } = ed.score.timeline
  if (bar !== undefined) return bars[bar] && { first: bar, last: bar }
  const { indices, count } = ed.selection
  if (!count) {
    const first = bars.findIndex(b => b.id === ed.state.measure && !b.items.length)
    if (first >= 0) return { first, last: first }
    return
  }
  if (ed.state.lane || count === 1) return
  const selected = new Set(indices)
  const first = items[indices[0]].bar, last = items[indices[count - 1]].bar
  if (bars.slice(first, last + 1).every(b => b.items.every(t => selected.has(t.index)))) return { first, last }
}

export function copyMusic(ed: Editor, bar?: number): MusicClip {
  const music = ed.score.snapshot.score.body.Music
  if (!music) throw Error('请先打开乐谱')
  const range = wholeBars(ed, bar)
  const { items, bars } = ed.score.timeline
  const chosen = range ? bars.slice(range.first, range.last + 1).flatMap(b => b.items)
    : ed.selection.indices.map(i => items[i])
  const events = new Set(chosen.map(t => t.note.id))
  const pitches = new Set(chosen.flatMap(t => t.note.pitches.map(p => p.id!)))
  const ids = new Set(range ? bars.slice(range.first, range.last + 1).map(b => b.id) : [])
  const marks = music.marks.filter(({ kind: m }) => {
    const span = m.Range ?? m.Lyric
    if (span) {
      if (span.end && events.has(span.start) !== events.has(span.end)) throw Error('请完整选中跨界连线或一字多音')
      return events.has(span.start)
    }
    if (m.Tie) {
      if (pitches.has(m.Tie.from) !== pitches.has(m.Tie.to)) throw Error('请完整选中延音线两端')
      return pitches.has(m.Tie.from)
    }
    if (m.Finger) return pitches.has(m.Finger.note)
    const anchor = (m.Point ?? m.Navigation)?.anchor
    if (anchor && (ids.has(anchor.Fixed?.[0] ?? anchor.Start ?? anchor.End ?? -1) ||
        events.has(anchor.Before ?? anchor.After ?? -1))) {
      if (m.Navigation || m.Point?.name === 'toClef' || (!anchor.Before && !anchor.After))
        throw Error('选区包含跳转、谱号变化或固定拍位记号，请调整范围')
      return true
    }
    return false
  })
  if (range) {
    const { first, last } = range
    const measures = music.measures.slice(first, last + 1)
    if (measures.some(m => m.key || m.meter || m.pickup)) throw Error('请避开转调、变拍或弱起小节')
    if (music.boundaries.slice(first, last + 2).some(b => typeof b.line === 'object') ||
      music.groups.some(g => music.measures.findIndex(m => m.id === g.start) <= last && music.measures.findIndex(m => m.id === g.end) >= first) ||
      music.marks.some(({ kind: { Ending: e } }) => e && music.boundaries.findIndex(b => b.id === e.start) <= last && music.boundaries.findIndex(b => b.id === e.end) > first) ||
      chosen.some(t => t.note.kind === 'repeatBar')) throw Error('请先处理选区内的反复段、房号或多小节组合')
    return { kind: 'measures', measures, marks }
  }
  const start = chosen[0]
  if (!start || chosen.some(t => t.bar !== start.bar || t.voice !== start.voice) || !ed.selection.contiguous)
    throw Error('请选择同一小节、同一声部的连续音符，或选中完整小节')
  const nodes = music.measures[start.bar].voices[start.voice].filter(n => 'Event' in n && events.has(n.Event.id))
  if (nodes.length !== events.size || nodes.some(n => 'Event' in n && (n.Event.before.length || n.Event.after.length)))
    throw Error('含倚音、连音组或震音时请复制完整小节')
  return { kind: 'events', nodes, marks, voice: start.voice }
}

export function pasteMusic(ed: Editor, clip: MusicClip, bar?: number) {
  const { items, bars } = ed.score.timeline
  const last = items[ed.selection.last]
  if (clip.kind === 'measures') {
    const after = bars[bar ?? last?.bar ?? -1]?.id ?? ed.state.measure
    if (!after) throw Error('请先选择要粘贴到哪一小节后面')
    return ed.apply({ type: 'pasteMeasures', after, marks: clip.marks, measures: clip.measures.map(m =>
      Object.entries(m.voices).map(([voice, nodes]) => [Number(voice), nodes])) }, true)
  }
  if (!last || clip.voice !== last.voice) throw Error('请在原声部选择粘贴位置')
  return ed.apply({ type: 'pasteEvents', after: last.note.id, nodes: clip.nodes, marks: clip.marks }, true)
}
