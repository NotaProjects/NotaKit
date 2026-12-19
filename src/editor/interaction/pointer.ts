import type { Editor } from '../../core/edit'
import type { Hit, View } from '../../engine/layout'
import { element } from '../../engine/svg'
import { closestPitch, entryRadius, isRest, locate, noteAt, point, type Target } from './geometry'
import type { usePitchDrag } from './pitchDrag'
import { ledgerLines } from './pitchPreview'
import { selectionDrag } from './selectionDrag'
import { voicePicker } from '../voices/voicePicker'

export function bindPointer(
  svg: SVGSVGElement,
  editor: Editor,
  view: View,
  hits: Hit[],
  targets: Target[],
  selectLayer: (numeric: boolean) => void,
  drag: ReturnType<typeof usePitchDrag>,
  picking: () => boolean,
  signal: AbortSignal,
  voiceMenu: (index: number, x: number, y: number) => void,
) {
  // 紧凑谱面的 SVG 可能在加线之前就结束。只在上下留白接收录入事件。
  if (!svg.dataset.paper && (view === 'staff' || view === 'mixed')) {
    const box = svg.viewBox.baseVal
    const extra = Math.max(0, ...hits.filter(h => h.id?.kind === 'system').map(h => (h.m?.[4] ?? 0) * 5 * (entryRadius - 4)))
    for (const y of [box.y - extra, box.y + box.height]) {
      svg.append(element('rect', { class: 'entry-margin', x: box.x, y, width: box.width, height: extra, fill: 'transparent' }))
    }
  }
  const ghost = element('g', { class: 'note-preview', opacity: 0.65, 'pointer-events': 'none' })
  const spot = (e: PointerEvent, target?: Target) => {
    if (target && !target.measure) {
      if (!isRest(editor.score, target)) return
      const pos = locate(editor.score, hits, targets, point(svg, e), target)
      return pos && { ...pos, rest: target.id }
    }
    return locate(editor.score, hits, targets, point(svg, e))
  }
  // 键盘写入首音会继续接收按键，只有显式开启铅笔才允许点击空白落音。
  const pencil = () => editor.state.entering && editor.state.pencil
  const pickVoice = voicePicker(editor, svg, targets)
  const multiple = editor.score.timeline.voices.size > 1
  if (multiple) svg.oncontextmenu = e => {
    const target = noteAt(targets, e.target)
    if (!target || target.measure) return
    e.preventDefault()
    // 重叠音符优先使用已经轮选到的声部。
    const selected = editor.note?.id
    const same = selected && targets.some(t => {
      if (t.id !== selected && !t.shared?.includes(selected)) return false
      const box = t.box.getBoundingClientRect()
      return e.clientX >= box.left && e.clientX <= box.right && e.clientY >= box.top && e.clientY <= box.bottom
    })
    const index = same ? editor.state.selected : editor.score.timeline.byId.get(target.id)?.index ?? -1
    voiceMenu(index, e.clientX, e.clientY)
  }

  svg.onpointerdown = e => {
    if (!e.isPrimary || e.button !== 0) return
    const target = pickVoice(noteAt(targets, e.target), e, picking())
    ghost.remove()
    if (target?.measure && (!pencil() || target.numeric || picking() || e.shiftKey)) {
      selectLayer(target.numeric)
      if (target.continuation === undefined) editor.selectMeasure(target.measure,target.voice)
      return
    }
    if (target && !picking() && (e.metaKey || e.ctrlKey)) {
      selectLayer(target.numeric)
      editor.toggle(editor.score.timeline.byId.get(target.id)?.index ?? -1)
      return
    }
    const extend = picking() || e.shiftKey
    if (pencil() && !extend && (!target || target.measure || isRest(editor.score, target))) {
      if (view === 'original') return
      const pos = spot(e, target)
      if (pos) {
        selectLayer(false)
        const pitch = view === 'single' ? 'rhythm' : pos.pitch
        if (pos.rest !== undefined) editor.overwriteRest(pos.rest, pitch)
        else editor.insert(pitch, pos.index, pos.before, pos.measure ? { measure: pos.measure, voice: pos.voice } : undefined)
      }
      return
    }
    if (!target) {
      if (!extend) editor.select(-1)
      selectionDrag(e, svg, editor, targets, signal)
      return
    }
    selectLayer(target.numeric)
    const index = editor.score.timeline.byId.get(target.id)?.index ?? -1
    const part = extend || view === 'single' ? -1 : closestPitch(editor.score, target, point(svg, e), hits)
    const pitches = editor.score.notes[index]?.pitches ?? []
    editor.select(index, extend, pitches.length > 1 && part >= 0 ? pitches[part]?.id : undefined)
    const pitch = extend ? undefined : editor.audition()
    selectionDrag(e, svg, editor, targets, signal,
      target.numeric || part < 0 ? undefined : drag.prepare(e, svg, target, part, hits, pitch),
      multiple && !extend ? () => voiceMenu(index, e.clientX, e.clientY) : undefined)
  }

  svg.onpointermove = e => {
    ghost.remove()
    const target = noteAt(targets, e.target)
    if (
      !pencil() ||
      picking() ||
      e.shiftKey ||
      (e.target as Element).closest('.signature,.nk-barline,.nk-break') ||
      view === 'original' || view === 'single' ||
      !e.isPrimary ||
      e.buttons
    )
      return
    const pos = spot(e, target)
    if (!pos) return
    const { x, y, step, line } = pos
    ghost.setAttribute('transform', `translate(${x} ${y}) scale(${step})`)
    ghost.replaceChildren(element('ellipse', { rx: 1.2, ry: 1 }))
    for (const offset of ledgerLines(line)) {
      ghost.append(element('line', {
        x1: -1.8, x2: 1.8, y1: offset, y2: offset, stroke: 'var(--nk-accent)', 'stroke-width': 0.3,
      }))
    }
    svg.append(ghost)
  }

  svg.onpointerleave = () => ghost.remove()
}
