import type { HitLayer } from './pageLayers'
import type { Score } from '../../core/score'
import { contextAt } from '../../notation/context'
import { inKey, staffStep } from '../../core/pitch'
import { element } from '../../engine/svg'
import type { Hit, View } from '../../engine/layout'

export interface Target {
  id: number
  noteId?: number
  numeric: boolean
  x: number
  y: number
  staffTop?: number
  continuation?: number
  measure?:number
  voice?:number
  shared?: number[]
  heads?:{id:number;x:number;y:number}[]
  system: number
  group: SVGElement
  box: SVGRectElement
}

// 尚无音符或空小节命中框时，沿用实际谱首的位置，避免把整页纸当成谱行。
export function emptyCaret(hits: Hit[], ptPerUnit: number, view: View) {
  if (view === 'original') {
    const header = hits.flatMap(h => (h.hdr === 'hdr-keysig' || h.hdr === 'hdr-time') && h.ink ? [h.ink] : [])
    if (!header.length) return
    return {
      x: Math.min(...header.map(b => b[0])) + 2 / ptPerUnit,
      y: Math.max(...header.map(b => b[3])) + 16 / ptPerUnit,
    }
  }
  const index = hits.findIndex(h => h.id?.kind === 'system')
  const system = hits[index]
  if (!system?.m || !system.ink) return
  const [, , left, , scale, top] = system.m
  let start = left
  for (const hit of hits) {
    if (hit.up === index && hit.hdr === 'signature' && hit.ink) start = Math.max(start, hit.ink[2])
  }
  return { x: Math.min(start + 15 / ptPerUnit, system.ink[2] - 2 / ptPerUnit), y: top + 20 * scale }
}

export function mapNotes({ svg, node }: HitLayer, hits: Hit[], view: View) {
  const targets: Target[] = []
  for (const hit of hits) {
    if (hit.id?.kind !== 'note' || !hit.id.id || !hit.ink || hit.el < 0) continue
    const [l, t, r, b] = hit.ink
    const numeric = view === 'original' || (view === 'mixed' && hit.data?.cx === undefined)
    const x = (l + r) / 2
    const y = (t + b) / 2
    const pad = view === 'original' ? 2.5 : 4
    const box = element('rect', {
      x: l - pad,
      y: t - pad,
      width: r - l + pad * 2,
      height: b - t + pad * 2,
      rx: pad,
      // 只参与命中，悬停、选中和空小节的填色由样式指定。
      fill: 'none', 'pointer-events': 'visibleFill',
      'data-layer': numeric ? 'number' : 'staff',
    })
    const group = node(hit.el)
    if (group.classList.contains('blank-position')) box.classList.add('blank-position')
    const measure = hit.data?.measureId
    if (measure) {
      box.removeAttribute('data-layer')
      box.dataset.measure=String(measure)
      box.classList.add('blank-position')
      box.setAttribute('role','button')
      box.setAttribute('aria-label','空小节')
    } else box.dataset.note = group.dataset.note = String(hit.id.id)
    const m=hit.m
    const heads=m?hit.data?.heads?.map(({id,x,y})=>({id,x:m[0]*x+m[1]*y+m[2],y:m[3]*x+m[4]*y+m[5]})):undefined
    targets.push({ group, box, numeric, measure, noteId: hit.data?.noteId, voice:hit.data?.voiceId, heads, id: hit.id.id, system: hit.up, staffTop: numeric ? undefined : hit.m?.[5], x, y })
    svg.append(box)
  }
  return targets
}

// 与 Dolce ScorePainter.noteAt 相同，沿命中元素向上找到所属的音符组。
export function noteAt(targets: Target[], target: EventTarget | null) {
  const el = target instanceof Element ? target.closest('[data-note],rect.blank-position') : null
  return targets.find(n => n.box === el || n.group === el)
}

export function point(svg: SVGSVGElement, event: PointerEvent) {
  const inverse = svg.getScreenCTM()!.inverse()
  return new DOMPoint(event.clientX, event.clientY).matrixTransform(inverse)
}

// 从中线到最外侧谱线为 4 步，再向外允许 6 条加线。
export const entryRadius = 4 + 6 * 2

export function isRest(score: Score, target: Target) {
  const note = score.timeline.byId.get(target.id)?.note
  return !target.numeric && !target.measure && note && !note.pitches.length && (!note.kind || note.kind === 'barRest')
}

export function locate(score: Score, hits: Hit[], targets: Target[], p: DOMPoint, drag?: Target) {
  let best = Infinity
  let result
  for (const [i, hit] of hits.entries()) {
    if (hit.id?.kind !== 'system' || !hit.m || !hit.ink) continue
    if (drag && i !== drag.system) continue
    // 同一系统可能包含多行谱表。Dolce 将各音符组的局部原点放在所在谱表的最上方线。
    const [, , left, , scale, systemTop] = hit.m
    const step = 5 * scale
    if (!drag && (p.x < left + 10 * step || p.x > hit.ink[2])) continue
    const rows = new Map<number, Target[]>()
    for (const t of drag ? [drag] : targets) {
      if (t.numeric || t.system !== i) continue
      const y = t.staffTop ?? systemTop
      if (!rows.has(y)) rows.set(y, [])
      rows.get(y)!.push(t)
    }
    if (!rows.size && !score.notes.length) rows.set(systemTop, [])
    for (const [top, row] of rows) {
      const dist = Math.abs(p.y - top - 4 * step)
      if (dist >= best || (!drag && dist >= (entryRadius + 0.5) * step)) continue
      row.sort((a, b) => a.x - b.x)
      const empty = row.find(n => {
        if (!n.measure) return false
        const bounds = n.box.getBBox()
        return p.x >= bounds.x && p.x <= bounds.x + bounds.width
      }) ?? (row.length === 1 && row[0].measure ? row[0] : undefined)
      const next = row.find(n => !n.measure && n.x > p.x)
      // 在休止符的横向命中范围内，上下移动只改变音高。
      const rest = !drag && !empty ? row.find(n => {
        if (!isRest(score, n)) return false
        const bounds = n.box.getBBox()
        return p.x >= bounds.x && p.x <= bounds.x + bounds.width
      }) : undefined
      const anchor = drag ?? empty ?? rest ?? next ?? row.at(-1)
      const ref = anchor?.continuation ?? (anchor ? score.timeline.byId.get(anchor.id)?.index ?? -1 : -1)
      const before = !!rest || (!!next && !empty)
      const index = before ? ref : ref + 1
      const line = Math.round((p.y - top) / step)
      const measure = empty?.continuation === undefined ? empty?.measure : undefined
      const active = contextAt(score, ref, measure, empty?.voice, !before && !drag)
      const pitch = inKey(active.top - line, active.fifths)
      if (pitch.octave < 0 || pitch.octave > 8) continue
      best = dist
      result = { measure, rest: rest?.id, voice: empty?.voice, x: drag?.x ?? rest?.x ?? p.x, y: top + line * step, pitch, index, step, line, before }
    }
  }
  return result
}

export function closestPitch(score: Score, target: Target, p: DOMPoint, hits: Hit[]) {
  const pitches = score.notes.find(n => n.id === target.id)?.pitches
  if (!pitches?.length) return -1
  if (target.noteId) return pitches.findIndex(n => n.id === target.noteId)
  if (target.heads?.length) {
    const distance=(head:{x:number;y:number})=>Math.hypot(p.x-head.x,p.y-head.y)
    const head=target.heads.reduce((a,b)=>distance(a)<=distance(b)?a:b)
    const index=pitches.findIndex(q=>q.id===head.id)
    if(index>=0)return index
  }
  if(target.numeric)return -1
  const pos = locate(score, hits, [], p, target)
  if (!pos || !pitches.length) return -1
  const distance = (i: number) => Math.abs(staffStep(pitches[i]) - staffStep(pos.pitch))
  return pitches.reduce((best, _, i) => (distance(i) < distance(best) ? i : best), 0)
}
