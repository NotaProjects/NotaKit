import type { Hit } from '../../engine/layout'
import type { PlaybackPosition } from '../../engine/performance'

// 与 Dolce playhead.ts 一样，每次换排版结果只合并一次各行的范围。
export function playhead(screen: HTMLElement, svg: SVGSVGElement, hits: Hit[], followPlayhead: (target: HTMLElement) => void) {
  const events = new Map<number, Hit[]>()
  const spans = new Map<number, { top: number; bottom: number }>()
  for (const hit of hits) {
    if (!hit.ink) continue
    if (hit.id?.kind === 'note' && hit.id.id) {
      const key = hit.data?.measureId ?? hit.id.id
      const list = events.get(key) ?? []
      list.push(hit)
      events.set(key, list)
    } else if (hit.id?.kind !== 'barline') continue
    // 留白框、全休止符可能都在谱线内。用小节线保证光标至少贯穿整行谱表。
    const row = spans.get(hit.up)
    const [, top, , bottom] = hit.ink
    spans.set(hit.up, { top: Math.min(row?.top ?? top, top), bottom: Math.max(row?.bottom ?? bottom, bottom) })
  }
  const line = document.createElement('span')
  line.className = 'nk-playhead'
  line.ariaHidden = 'true'
  let position: PlaybackPosition | null = null
  let following = false
  function draw(follow: boolean) {
    if (!position) return line.remove()
    const cells = position.events.flatMap(id => events.get(id) ?? [])
    const hit = cells.find(h => h.data?.cx !== undefined) ?? cells[0] ?? events.get(position.measure)?.[0]
    const matrix = svg.getScreenCTM()
    if (!hit?.ink || !matrix) return line.remove()
    const { top, bottom } = spans.get(hit.up)!
    const x = hit.m && hit.data?.cx !== undefined ? hit.m[0] * hit.data.cx + hit.m[2] : (hit.ink[0] + hit.ink[2]) / 2
    const box = screen.getBoundingClientRect()
    line.style.left = (matrix.a * x + matrix.e - box.left) + 'px'
    line.style.top = (matrix.d * (top - 4) + matrix.f - box.top) + 'px'
    line.style.height = (matrix.d * (bottom - top + 8)) + 'px'
    line.dataset.bar = String(position.bar)
    line.dataset.occurrence = String(position.occurrence)
    if (!line.parentNode) screen.append(line)
    if (follow) {
      followPlayhead(line)
      // 默认软键盘吸附在可视区域底部，跟随时为它留出空间。
      const keyboard = screen.closest('.nk-paper')?.querySelector<HTMLElement>('.nk-keyboard')
      line.style.scrollMarginBottom = ((keyboard?.offsetHeight ?? 0) + 8) + 'px'
      line.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    }
  }
  const observer = new ResizeObserver(() => draw(following))
  observer.observe(svg)
  return {
    move(next: PlaybackPosition | null, follow: boolean) {
      position = next
      following = follow
      draw(follow)
    },
    dispose() {
      observer.disconnect()
      line.remove()
    },
  }
}
