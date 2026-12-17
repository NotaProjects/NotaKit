import type { Editor } from '../../core/edit'
import type { Hit, View } from '../../engine/layout'
import { element } from '../../engine/svg'
import { closestPitch, locate, noteAt, point, type Target } from './geometry'
import type { usePitchDrag } from './pitchDrag'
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
  const ghost = element('ellipse', { class: 'note-preview', opacity: 0.65, 'pointer-events': 'none' })
  const spot = (e: PointerEvent) => locate(editor.score, hits, targets, point(svg, e))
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
    const index = same ? editor.state.selected : editor.score.notes.findIndex(n => n.id === target.id)
    voiceMenu(index, e.clientX, e.clientY)
  }

  svg.onpointerdown = e => {
    if (!e.isPrimary || e.button !== 0) return
    const target = pickVoice(noteAt(targets, e.target), e, picking())
    ghost.remove()
    if (target?.measure && (!pencil() || target.numeric || picking() || e.shiftKey)) {
      selectLayer(target.numeric)
      editor.selectMeasure(target.measure,target.voice)
      return
    }
    if (target && !picking() && (e.metaKey || e.ctrlKey)) {
      selectLayer(target.numeric)
      editor.toggle(editor.score.notes.findIndex(n => n.id === target.id))
      return
    }
    const extend = picking() || e.shiftKey
    if ((!target || target.measure) && pencil() && !extend) {
      if (view === 'original') return
      const pos = spot(e)
      if (pos) {
        selectLayer(false)
        editor.insert(view === 'single' ? 'rhythm' : pos.pitch, pos.index, pos.before, pos.measure ? { measure: pos.measure, voice: pos.voice } : undefined)
      }
      return
    }
    if (!target) {
      if (!extend) editor.select(-1)
      selectionDrag(e, svg, editor, targets, signal)
      return
    }
    selectLayer(target.numeric)
    const index = editor.score.notes.findIndex(n => n.id === target.id)
    const part = extend || view === 'single' ? -1 : closestPitch(editor.score, target, point(svg, e), hits)
    const pitches = editor.score.notes[index]?.pitches ?? []
    editor.select(index, extend, pitches.length > 1 && part >= 0 ? pitches[part]?.id : undefined)
    const pitch = extend ? undefined : editor.audition()
    selectionDrag(e, svg, editor, targets, signal,
      target.numeric || part < 0 ? undefined : current => drag.begin(e, svg, target, part, hits, current, pitch),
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
      e.buttons ||
      (target && !target.measure)
    )
      return
    const pos = spot(e)
    if (!pos) return
    ghost.setAttribute('cx', String(pos.x))
    ghost.setAttribute('cy', String(pos.y))
    ghost.setAttribute('rx', String(pos.step * 1.2))
    ghost.setAttribute('ry', String(pos.step))
    svg.append(ghost)
  }

  svg.onpointerleave = () => ghost.remove()
}
