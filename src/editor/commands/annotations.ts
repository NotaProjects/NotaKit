import { element } from '../../engine/svg'
import type { Fragment, Hit } from '../../engine/layout'
import type { ToolPage } from '../controls/toolbar/toolPage'
import type { Music } from '../../core/snapshot'
import type { Editor } from '../../core/edit'
import { pitchName } from '../../core/pitch'
import { labels } from '../marks/catalog'

// 简谱的拍值、等号和速度数字是多个字形，同一行中的同一记号只需一个点击区。
function markTargets(hits: Hit[]) {
  const targets = new Map<string, { mark: number; ink: NonNullable<Hit['ink']> }>()
  for (const hit of hits) {
    const mark = hit.data?.markId
    if (!mark || !hit.ink || hit.el < 0) continue
    const key = mark + '/' + hit.up
    const prior = targets.get(key)
    if (!prior) targets.set(key, { mark, ink: hit.ink })
    else {
      const [l, t, r, b] = prior.ink
      const [x, y, right, bottom] = hit.ink
      prior.ink = [Math.min(l, x), Math.min(t, y), Math.max(r, right), Math.max(b, bottom)]
    }
  }
  return targets.values()
}

interface AnnotationIndex {
  marks: Map<number, Music['marks'][number]['kind']>
  tones: Map<number, { index: number; name: string }>
}

export function annotationIndex(editor: Editor): AnnotationIndex {
  const marks = new Map(editor.score.snapshot.score.body.Music?.marks.map(m => [m.id, m.kind]))
  const tones = new Map<number, { index: number; name: string }>()
  if ([...marks.values()].some(kind => kind.Finger)) {
    for (const item of editor.score.timeline.items) {
      if (editor.state.lane && editor.state.lane !== item.lane) continue
      for (const pitch of item.note.pitches) tones.set(pitch.id!, { index: item.index, name: pitchName(pitch) })
    }
  }
  return { marks, tones }
}

export function bindAnnotations(
  svg: SVGElement,
  fragment: Fragment,
  editor: Editor,
  { marks, tones }: AnnotationIndex,
  show: (p: ToolPage) => void,
  editableText = false,
) {
  for (const { mark, ink } of markTargets(fragment.hits)) {
    const k = marks.get(mark)
    const point = k?.Point ?? k?.Navigation
    const finger = k?.Finger
    const tone = finger && tones.get(finger.note)
    const tempo = k?.Point?.name === 'tempo'
    const text = editableText && point && ['text', 'below', 'chord', 'function', 'roman'].includes(point.name)
    if (!tone && !tempo && !text && (!point || point.anchor.Before || point.anchor.After)) continue
    const open = () => {
      if (tone && finger) {
        editor.select(tone.index, false, finger.note)
        show({ kind: 'finger', mark })
      } else if (tempo) {
        const before = point?.anchor.Before
        const index = before ? editor.score.timeline.byId.get(before)?.index ?? -1 : -1
        if (index >= 0) editor.select(index)
        show({ kind: 'metronome', mark: index < 0 ? mark : undefined })
      } else {
        const anchor = point?.anchor.Before ?? point?.anchor.After
        const index = anchor && editor.score.timeline.byId.get(anchor)?.index
        if (index !== undefined && index >= 0) editor.select(index)
        show({ kind: 'annotation', mark })
      }
    }
    const [x, y, right, bottom] = ink
    const pad = (tone ? 0.5 : 1.5) / fragment.ptPerUnit
    const box = element('rect', {
      x: x - pad,
      y: y - pad,
      width: right - x + 2 * pad,
      height: bottom - y + 2 * pad,
      rx: pad,
      role: 'button',
      tabindex: 0,
      class: 'signature',
      'aria-label': tone ? '编辑 ' + tone.name + ' 指法 ' + finger!.text : '编辑' + (labels[point!.name] ?? point!.name),
      fill: 'transparent',
    })
    box.onpointerdown = (e) => e.stopPropagation()
    box.onclick = open
    box.onkeydown = (e) => {
      if (e.key !== 'Enter' && e.key !== ' ') return
      e.preventDefault()
      open()
    }
    svg.append(box)
  }
}
