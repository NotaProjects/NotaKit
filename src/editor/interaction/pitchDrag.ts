import { onScopeDispose, watch } from 'vue'
import { setPitch } from '../../core/commands'
import type { Editor } from '../../core/edit'
import { inKey, staffStep } from '../../core/pitch'
import type { Command } from '../../core/snapshot'
import type { Hit } from '../../engine/layout'
import { contextAt } from '../../notation/context'
import type { Target } from './geometry'
import { pitchPreview, previewLayer } from './pitchPreview'

export function usePitchDrag(editor: Editor) {
  const layer = previewLayer()
  let cleanup: (() => void) | undefined

  function cancel() {
    cleanup?.()
    cleanup = undefined
    layer.removeAttribute('style')
  }
  watch(() => editor.state, cancel, { flush: 'sync' })
  onScopeDispose(cancel)

  function prepare(event: PointerEvent, svg: SVGSVGElement, target: Target, part: number, hits: Hit[], previousPitch?: number) {
    cancel()
    const { score, selected } = editor.state
    const system = hits[target.system]?.m
    const matrix = svg.getScreenCTM()
    if (!system || !matrix) return
    const tone = score.notes[selected]?.pitches[part]
    const note = tone?.id
    if (note === undefined) return
    const origin = staffStep(tone)
    const step = 5 * system[4] * matrix.d
    if (step <= 0) return
    const { top, fifths } = contextAt(score, selected)
    // 在符头上按下时，把指针对到最近的线或间。抓住符干时保留抓取偏移。
    const staffTop = target.staffTop ?? system[5]
    const staffY = matrix.f + staffTop * matrix.d
    const center = staffY + (top - origin) * step
    const anchor = Math.abs(event.clientY - center) <= step ? center : event.clientY
    // 按下时和选区一起定位画布，首个纵向移动只需绘制。横拖仍交给框选。
    const overlay = pitchPreview(layer, target, note, matrix, staffY, step)
    if (!overlay) return
    let cancelled = false
    cleanup = () => { cancelled = true }
    let previous = origin
    let pending: Command | undefined

    const move = (e: PointerEvent) => {
      if (e.pointerId !== event.pointerId) return
      const dy = anchor - e.clientY
      const line = origin + (Math.abs(event.clientY - e.clientY) < 3 ? 0 : Math.round(dy / step))
      if (line === previous || line < 0 || line >= 63) return
      previous = line
      if (line === origin) {
        pending = undefined
        overlay.clear()
      } else {
        const pitch = inKey(line, fifths)
        pending = setPitch(note, pitch)
        overlay.show(top - line, pitch.alter)
      }
      previousPitch = editor.audition(note, pending, previousPitch)
    }

    function finish(e: PointerEvent) {
      if (e.pointerId !== event.pointerId) return
      move(e)
      cancel()
      if (pending) editor.apply(pending, false, false)
    }

    function interrupted(e: PointerEvent) {
      if (e.pointerId === event.pointerId) cancel()
    }

    return (current: PointerEvent) => {
      if (cancelled) return
      const host = svg.parentElement!
      host.setPointerCapture(event.pointerId)
      host.addEventListener('pointermove', move)
      host.addEventListener('pointerup', finish)
      host.addEventListener('pointercancel', interrupted)
      host.addEventListener('lostpointercapture', interrupted)
      cleanup = () => {
        host.removeEventListener('pointermove', move)
        host.removeEventListener('pointerup', finish)
        host.removeEventListener('pointercancel', interrupted)
        host.removeEventListener('lostpointercapture', interrupted)
        if (host.hasPointerCapture(event.pointerId)) host.releasePointerCapture(event.pointerId)
      }
      move(current)
    }
  }

  return { prepare, cancel, layer }
}
