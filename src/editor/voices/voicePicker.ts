import type { Editor } from '../../core/edit'
import { point, type Target } from '../interaction/geometry'

// 只在「全部」下轮选。一次按下只取每个声部最近的一个音，避免轮到
// 同一和弦的另一个数字或长休止的下一个零。
export function voicePicker(editor: Editor, svg: SVGSVGElement, targets: Target[]) {
  const { voices, items } = editor.score.timeline
  if (editor.state.lane || voices.size < 2) return (target?: Target) => target
  const voiceOf = new Map(items.map(t => [t.note.id, t.voice]))
  const boxes = new Map<Element, Target>(targets.map(t => [t.box, t]))
  let last: { x: number; y: number; voice: number; id: number } | undefined

  return (target: Target | undefined, event: PointerEvent, picking: boolean) => {
    const previous = last
    last = undefined
    if (!target || picking || event.metaKey || event.ctrlKey || event.shiftKey) return target
    const { clientX: x, clientY: y } = event
    const p = point(svg, event)
    const root = svg.getRootNode() as Document | ShadowRoot
    const choices = new Map<number, { hit: Target; distance: number }>()
    for (const el of root.elementsFromPoint(x, y)) {
      const hit = boxes.get(el)
      if (!hit || hit.numeric !== target.numeric || hit.system !== target.system) continue
      const heads = hit.heads?.length ? hit.heads : [hit]
      const distance = Math.min(...heads.map(h => Math.hypot(h.x - p.x, h.y - p.y)))
      for (const id of [hit.id, ...(hit.shared ?? [])]) {
        const voice = hit.measure ? hit.voice : voiceOf.get(id)
        if (voice === undefined || (choices.get(voice)?.distance ?? Infinity) <= distance) continue
        choices.set(voice, { hit: id === hit.id ? hit : { ...hit, id }, distance })
      }
    }
    if (choices.size < 2) return target
    const order = [...voices.values()].filter(v => choices.has(v))
    const active = editor.note?.id ?? editor.state.measure
    const repeat = previous && previous.id === active && choices.has(previous.voice) &&
      Math.hypot(previous.x - x, previous.y - y) <= (event.pointerType === 'touch' ? 10 : 4)
    const voice = repeat
      ? order[(order.indexOf(previous.voice) + 1) % order.length]
      : order.reduce((a, b) => choices.get(a)!.distance <= choices.get(b)!.distance ? a : b)
    const { hit } = choices.get(voice)!
    last = { x, y, voice, id: hit.id }
    return hit
  }
}
