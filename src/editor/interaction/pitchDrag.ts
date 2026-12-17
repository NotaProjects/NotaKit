import { contextAt } from '../../notation/context'
import { onScopeDispose, shallowRef, watch } from 'vue'
import { setPitch } from '../../core/commands'
import type { Editor } from '../../core/edit'
import { inKey, staffStep } from '../../core/pitch'
import type { Command } from '../../core/snapshot'
import type { Hit } from '../../engine/layout'
import type { Target } from './geometry'

export function usePitchDrag(editor: Editor) {
  const preview = shallowRef<Command>()
  let cleanup: (() => void) | undefined
  let frame: { box: DOMRect; width: string; height: string; top: number; id: number } | undefined

  function cancel() {
    cleanup?.()
    cleanup = undefined
    frame = undefined
    preview.value = undefined
  }
  watch(() => editor.state, cancel, { flush: 'sync' })
  onScopeDispose(cancel)

  function begin(event: PointerEvent, svg: SVGSVGElement, target: Target, part: number, hits: Hit[], current: PointerEvent, previousPitch?: number) {
    cancel()
    const { score, selected } = editor.state
    const system = hits[target.system]?.m
    const matrix = svg.getScreenCTM()
    if (!system || !matrix) return
    const origin = staffStep(score.notes[selected].pitches[part])
    const step = 5 * system[4] * matrix.d
    if (step <= 0) return
    const { top, fifths } = contextAt(score, selected)
    // 在符头上按下时，把指针对到最近的线或间。抓住符干时保留抓取偏移。
    const staffTop = target.staffTop ?? system[5]
    const center = matrix.f + staffTop * matrix.d + (top - origin) * step
    const anchor = Math.abs(event.clientY - center) <= step ? center : event.clientY
    frame = {
      box: svg.viewBox.baseVal, top: staffTop, id: target.id,
      width: svg.getAttribute('width')!, height: svg.getAttribute('height')!,
    }
    let previous = origin

    function move(e: PointerEvent) {
      if (e.pointerId !== event.pointerId) return
      const dy = anchor - e.clientY
      const line = origin + (Math.abs(event.clientY - e.clientY) < 3 ? 0 : Math.round(dy / step))
      if (line === previous || line < 0 || line >= 63) return
      previous = line
      preview.value = line === origin ? undefined : setPitch(score.notes[selected].pitches[part].id!, inKey(line, fifths))
      previousPitch = editor.audition(score.notes[selected].pitches[part].id, preview.value, previousPitch)
    }

    function finish(e: PointerEvent) {
      if (e.pointerId !== event.pointerId) return
      move(e)
      const result = preview.value
      cancel()
      if (result) editor.apply(result, false, false)
    }

    function interrupted(e: PointerEvent) {
      if (e.pointerId === event.pointerId) cancel()
    }

    // 每次排版都会替换 SVG，指针捕获要留在稳定的父元素上。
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

  function align(svg: SVGSVGElement, targets: Target[], hits: Hit[]) {
    if (!frame || !preview.value) return
    // 临时加线和符干方向会改变裁切边界，拖动中保持原谱表高度和比例。
    const { id, box, top } = frame
    const target = targets.find(t => !t.numeric && t.id === id)
    const y = target && (target.staffTop ?? hits[target.system]?.m?.[5])
    if (y === undefined) return
    svg.setAttribute('width', frame.width)
    svg.setAttribute('height', frame.height)
    svg.setAttribute('viewBox', [box.x, box.y + y - top, box.width, box.height].join(' '))
  }

  return { preview, begin, align, cancel }
}
