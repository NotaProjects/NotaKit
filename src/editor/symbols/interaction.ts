import { watch } from 'vue'
import type { Editor } from '../../core/edit'
import { layout } from '../../engine/layout'
import { element } from '../../engine/svg'
import type { InteractionContext } from '../useNotaEditor'
import type { ViewHost } from '../view/viewHost'
import { keydown } from '../keyboard/keyboard'

export function attachSymbols(host: ViewHost, editor: Editor, ctx: InteractionContext, signal: AbortSignal) {
  const { area, screen } = host
  let stops: number[] = []
  const zoom = () => host.zoom ?? ctx.zoom.value
  function draw() {
    stops = []
    if (!editor.score.notation.tail.length) return host.clear()
    try {
      const result = layout(editor.session, editor.score, 'staff', { width: host.width ?? ctx.width.value })
      const display = host.present(result)
      const boxes = result.hits.flatMap(hit => hit.id?.kind === 'symbol' && hit.ink ? [hit.ink] : [])
      if (boxes.length !== editor.score.notation.tail.length) throw Error('无法定位音乐符号')
      const box = display.viewBox.baseVal
      stops = boxes.map(([left], i) => i ? (boxes[i - 1][2] + left) / 2 : left - 3)
      stops.push(boxes.at(-1)![2] + 3)
      display.style.width = box.width * 2.55 * zoom() / 100 + 'px'
      display.style.height = 'auto'
      display.append(element('line', {
        class: 'caret', y1: Math.min(box.y, -10), y2: Math.max(box.y + box.height, 10),
        'stroke-width': 2, 'vector-effect': 'non-scaling-stroke',
      }))
      reveal()
    } catch (e) {
      host.clear(String(e), draw)
    }
  }

  function reveal() {
    const caret = screen.querySelector('line.caret')
    const x = stops[editor.state.symbolCursor ?? 0]
    if (!caret || x === undefined) return
    caret.setAttribute('x1', String(x))
    caret.setAttribute('x2', String(x))
    const box = area.getBoundingClientRect()
    const pos = caret.getBoundingClientRect().left
    if (pos > box.right - 18) area.scrollLeft += pos - box.right + 28
    if (pos < box.left + 18) area.scrollLeft += pos - box.left - 28
  }

  function place(e: MouseEvent) {
    host.focus()
    const matrix = screen.querySelector('svg')?.getScreenCTM()
    if (!matrix) return
    const x = new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix.inverse()).x
    const pos = stops.findIndex((right, i) => i > 0 && x < (stops[i - 1] + right) / 2)
    ctx.api.moveSymbol(pos < 0 ? stops.length - 1 : pos - 1)
  }
  area.addEventListener('click', place, { signal })
  area.addEventListener('keydown', event => {
    if (event.target === area && !event.defaultPrevented) keydown(event, ctx.api, false)
  }, { signal })
  watch([() => editor.score, zoom, () => host.width ?? ctx.width.value], draw, { immediate: true })
  watch(() => editor.state.symbolCursor, reveal, { flush: 'post' })
}
