import type { HitLayer } from '../interaction/pageLayers'
import type { Fragment } from '../../engine/layout'
import { element } from '../../engine/svg'
import type { ToolPage } from '../controls/toolbar/toolPage'

// 小节线直接使用原谱的小节序号。双线和简五两层共用同一个编辑目标。
export function bindBarlines(
  { svg, node }: HitLayer,
  { hits, timeline, ptPerUnit }: Fragment,
  open: (page: ToolPage) => void,
  lane?: string,
  selectBreak?: (bar: number) => void
) {
  const breaks = new Map<number, { x: number; firstBottom: number; lastTop: number }>()
  const lines = new Map<
    string,
    { at: number; before: boolean; bar: number; x: number; right: number; y: number; height: number }
  >()
  for (const hit of hits) {
    const { id, ink } = hit
    if (id?.kind !== 'barline' || !ink || hit.el < 0) continue
    const before = id.edge === 'before'
    const bar = id.measure
    if (bar === undefined) continue
    const entries = timeline.bars[bar]?.items
    if (!entries) continue
    const voice = entries.filter((t) => t.lane === (lane || entries[0]?.lane))
    const at = (before ? voice[0] : voice.at(-1))?.index ?? -bar - 1
    const [x, y, right, bottom] = ink
    const key = [bar, before, y, bottom].join('/')
    const line = lines.get(key)
    if (line) {
      line.x = Math.min(x, line.x)
      line.right = Math.max(right, line.right)
    } else lines.set(key, { at, before, bar, x, right, y, height: bottom - y })
    const group = node(hit.el)
    group.dataset.line = (before ? 'before' : 'after') + at
  }
  for (const { at, before, bar, x, right, y, height } of lines.values()) {
    // 简五对照取两层小节线之间的空隙中点，单谱表取小节线中点。
    if (selectBreak && !before && timeline.bars[bar].right.flow !== 'Auto') {
      const prev = breaks.get(bar)
      breaks.set(bar, {
        x: Math.max(prev?.x ?? right, right),
        firstBottom: Math.min(prev?.firstBottom ?? Infinity, y + height),
        lastTop: Math.max(prev?.lastTop ?? -Infinity, y),
      })
    }
    const pad = 3.5 / ptPerUnit
    const box = element('rect', {
      x: x - pad,
      y: y - pad / 2,
      width: right - x + 2 * pad,
      height: height + pad,
      rx: pad / 2,
      'data-bar': bar,
      'data-line': (before ? 'before' : 'after') + at,
      class: 'nk-barline',
      role: 'button',
      tabindex: 0,
      'aria-label': '第 ' + (bar + 1) + (before ? ' 小节起始线' : ' 小节线'),
      fill: 'transparent',
    })
    const activate = () => open({ kind: 'barline', at, bar, before })
    box.onpointerdown = (e) => e.stopPropagation()
    box.onclick = activate
    box.onkeydown = (e) => {
      if (e.key !== 'Enter' && e.key !== ' ') return
      e.preventDefault()
      activate()
    }
    svg.append(box)
  }
  if (!selectBreak) return
  for (const [bar, { x, firstBottom, lastTop }] of breaks) {
    const y = (firstBottom + lastTop) / 2 - 6 / ptPerUnit
    const page = timeline.bars[bar].right.flow === 'Page'
    const label = page ? '强制分页' : '强制换行'
    const mark = element('g', {
      transform: 'translate(' + (x + 6 / ptPerUnit) + ' ' + y + ') scale(' + 1 / ptPerUnit + ')',
      class: 'nk-break', 'data-break-after': bar, role: 'button', 'aria-pressed': 'false', tabindex: 0,
      'aria-label': '第 ' + (bar + 1) + ' 小节后' + label,
    })
    const title = element('title', {})
    title.textContent = label + '，选中后按 Delete 或退格键删除'
    mark.append(title, element('rect', { x: -2, y: -2, width: 16, height: 16, rx: 3 }), element('path', {
      d: page ? 'M2 4V1h8v3 M1 6h2m2 0h2m2 0h2 M2 8v3h8V8' : 'M10.5 2v5H1.5m3-3-3 3 3 3',
      fill: 'none', stroke: 'currentColor', 'stroke-width': 1.2, 'stroke-linejoin': 'round', 'stroke-linecap': 'round',
    }))
    const activate = () => selectBreak(bar)
    mark.onpointerdown = e => e.stopPropagation()
    mark.onclick = activate
    mark.oncontextmenu = activate
    mark.onkeydown = e => {
      if (e.key !== 'Enter' && e.key !== ' ') return
      e.preventDefault()
      activate()
    }
    svg.append(mark)
  }
}
