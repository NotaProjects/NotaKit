import type { HitLayer } from '../interaction/pageLayers'
import { element } from '../../engine/svg'
import type { Fragment, Hit } from '../../engine/layout'
import type { Signature, ToolPage } from '../controls/toolbar/toolPage'

type Ink = NonNullable<Hit['ink']>
const labels = { key: '调号', time: '拍号', clef: '谱号' }

// 谱首与转调记号直接使用引擎量出的墨迹边界。只给屏幕副本加点击区。
export function bindSignatures({ svg, node }: HitLayer, fragment: Fragment, open: (page: ToolPage) => void) {
  const { hits, timeline, ptPerUnit } = fragment
  const pad = 1.6 / ptPerUnit
  function picker(field: Signature, [x, y, right, bottom]: Ink, target: Partial<ToolPage> = {}) {
    const box = element('rect', {
      x: x - pad,
      y: y - pad,
      width: right - x + 2 * pad,
      height: bottom - y + 2 * pad,
      rx: pad,
      class: 'signature',
      fill: 'transparent',
      role: 'button',
      tabindex: 0,
      'aria-label': (target.bar === undefined && target.at === undefined ? '选择' : '更改曲中') + labels[field],
    })
    const activate = () => open({ kind: field, ...target })
    box.onpointerdown = e => e.stopPropagation()
    box.onclick = activate
    box.onkeydown = e => {
      if (e.key !== 'Enter' && e.key !== ' ') return
      e.preventDefault()
      activate()
    }
    svg.append(box)
  }
  for (const field of ['key', 'time'] as const) {
    const boxes = hits.flatMap(h => (h.hdr === (field === 'key' ? 'hdr-keysig' : 'hdr-time') && h.ink ? [h.ink] : []))
    if (boxes.length)
      picker(field, [
        Math.min(...boxes.map(b => b[0])),
        Math.min(...boxes.map(b => b[1])),
        Math.max(...boxes.map(b => b[2])),
        Math.max(...boxes.map(b => b[3])),
      ])
  }
  for (const hit of hits) {
    if (hit.hdr !== 'signature' || !hit.ink || hit.el < 0) continue
    const classes = node(hit.el).getAttribute('class') ?? ''
    const change = classes.match(/\bnk-clef-mark-(\d+)/)
    if (change) {
      const ref = timeline.clefs.find(c => c.id === Number(change[1]))
      if (ref) picker('clef', hit.ink, { mark: ref.id, bar: ref.bar, at: ref.at, staff: timeline.parts.find(p => p.id === ref.staff)?.name })
      continue
    }
    const match = classes.match(/\bnk-(key|time|clef)-(\d+)(?:-(\d+))?/)
    if (!match) continue
    const field = match[1] as Signature
    const index = Number(match[2])
    if (field === 'clef') {
      const staff = timeline.parts[Number(match[3])]
      const ref = timeline.clefs.find(c => c.id === timeline.bars[index]?.signatures.clefs[staff?.id])
      picker(field, hit.ink, { staff: staff?.name, at: ref?.at, mark: ref?.id, bar: ref?.bar })
    } else {
      const bar = timeline.bars[index]
      const source = field === 'key' ? bar?.signatures.key : bar?.signatures.meter
      const origin = source ? timeline.bars.findIndex(b => b.id === source) : undefined
      picker(field, hit.ink, { bar: origin, at: origin === undefined ? undefined : timeline.bars[origin].items[0]?.index })
    }
  }
}
