import { native } from '../../notation/reader'
import type { Editor } from '../../core/edit'
import type { Bar, Music } from '../../core/snapshot'

type Nodes = Bar['voices'][number]
type Marks = Music['marks']
export type MusicClip = { marks: Marks } & (
  { kind: 'measures'; measures: Bar[] } |
  { kind: 'events'; nodes: Nodes; voice: number }
)

function source(ed: Editor, bar?: number) {
  const measure = bar === undefined ? ed.state.measure : ed.score.timeline.bars[bar]?.id
  if (bar !== undefined && !measure) throw Error('找不到所选小节')
  const events = ed.selection.indices.map(i => ed.score.notes[i].id)
  return JSON.stringify({ events, measure, measuresOnly: bar !== undefined, lane: !!ed.state.lane })
}

export function wholeBars(ed: Editor) {
  if (ed.symbols) return
  const range = JSON.parse(native(() => ed.session.whole_bars(source(ed))))
  if (range) return { first: range[0] as number, last: range[1] as number }
}

export function copyMusic(ed: Editor, bar?: number): MusicClip {
  return JSON.parse(native(() => ed.session.copy_music(source(ed, bar))))
}

export async function cutMusic(active: () => Editor, write: (clip: MusicClip) => Promise<void>, bar?: number) {
  const ed = active()
  const state = ed.state
  const selection = source(ed, bar)
  const clip = copyMusic(ed, bar)
  // 先固定源 ID，再交给宿主写入。不能使用异步返回时的当前选区删除。
  const commands = clip.kind === 'measures'
    ? clip.measures.map(m => ({ type: 'deleteMeasure', measure: m.id })).reverse()
    : [{ type: 'deleteEvents', events: ed.selection.indices.map(i => ed.score.notes[i].id) }]
  await write(clip)
  if (active() !== ed || ed.state !== state || selection !== source(ed, bar))
    throw Error('选区或乐谱已变化，未删除原内容')
  return ed.apply(commands, true)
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
