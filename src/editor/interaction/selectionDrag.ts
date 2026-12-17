import type { Editor } from '../../core/edit'
import { element } from '../../engine/svg'
import { point, type Target } from './geometry'

function boxSelection(svg: SVGSVGElement, targets: Target[], down: PointerEvent, editor: Editor) {
  const origin = point(svg, down)
  const rect = element('rect', { class: 'selection-area', 'pointer-events': 'none', 'aria-hidden': 'true' })
  const indices = new Map(editor.score.notes.map((n, i) => [n.id, i]))
  const boxes = targets.flatMap(t => {
    const area = t.box.getBBox()
    return [t.id, ...(t.shared ?? [])].filter(id => indices.has(id)).map(id => ({ area, index: indices.get(id)! }))
  })
  svg.append(rect)

  function update(e: PointerEvent) {
    const to = point(svg, e)
    const x = Math.min(origin.x, to.x)
    const y = Math.min(origin.y, to.y)
    const right = Math.max(origin.x, to.x)
    const bottom = Math.max(origin.y, to.y)
    rect.setAttribute('x', String(x))
    rect.setAttribute('y', String(y))
    rect.setAttribute('width', String(Math.max(1, right - x)))
    rect.setAttribute('height', String(Math.max(1, bottom - y)))
    const inside = new Set<number>()
    for (const { area, index } of boxes) {
      if (area.x > right || area.x + area.width < x || area.y > bottom || area.y + area.height < y) continue
      inside.add(index)
    }
    const { indices } = editor.selection
    if (indices.length === inside.size && indices.every(i => inside.has(i))) return
    const group = [...inside].sort((a, b) => a - b)
    if (group.length && group.at(-1)! - group[0] + 1 === group.length) {
      editor.select(group[0])
      if (group.length > 1) editor.select(group.at(-1)!, true)
    } else editor.pick(group)
  }

  return { update, remove: () => rect.remove() }
}

// 上下拖动音符改音高。横拖或从空白处起拖时框选，拖动途中不切换手势。
export function selectionDrag(
  down: PointerEvent,
  svg: SVGSVGElement,
  editor: Editor,
  targets: Target[],
  signal: AbortSignal,
  vertical?: (event: PointerEvent) => void,
  hold?: () => void,
) {
  if (!targets.length) return
  const host = svg.parentElement!
  const abort = new AbortController()
  const options = { signal: abort.signal }
  const score = editor.score
  let box: ReturnType<typeof boxSelection> | undefined
  const timer = hold && down.pointerType === 'touch' ? window.setTimeout(() => {
    abort.abort()
    if (svg.isConnected && editor.score === score) hold()
  }, 500) : undefined

  function move(e: PointerEvent) {
    if (e.pointerId !== down.pointerId) return
    if (editor.score !== score || !svg.isConnected) return abort.abort()
    if (!box) {
      const dx = Math.abs(e.clientX - down.clientX)
      const dy = Math.abs(e.clientY - down.clientY)
      if (Math.max(dx, dy) < (e.pointerType === 'touch' ? 6 : 3)) return
      clearTimeout(timer)
      if (vertical && dy > dx) {
        abort.abort()
        vertical(e)
        return
      }
      box = boxSelection(svg, targets, down, editor)
    }
    box.update(e)
  }

  host.setPointerCapture(down.pointerId)
  function cancel() {
    abort.abort()
    if (host.hasPointerCapture(down.pointerId)) host.releasePointerCapture(down.pointerId)
  }
  signal.addEventListener('abort', cancel)
  abort.signal.onabort = () => {
    clearTimeout(timer)
    signal.removeEventListener('abort', cancel)
    box?.remove()
  }
  host.addEventListener('pointermove', move, options)
  for (const event of ['pointerup', 'pointercancel', 'lostpointercapture']) {
    host.addEventListener(
      event,
      e => {
        if ((e as PointerEvent).pointerId === down.pointerId) abort.abort()
      },
      options
    )
  }
}
