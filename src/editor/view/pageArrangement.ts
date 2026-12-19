import type { LayoutResult } from '../../engine/layout'

export type PageArrangement = 'vertical' | 'horizontal' | 'spread'

export function pageColumns(arrangement: PageArrangement | undefined, count: number) {
  if (count < 2) return 1
  return arrangement === 'horizontal' ? count : arrangement === 'spread' ? 2 : 1
}

// 页码随预览缩放、滚动，字号保持不变。单独放在纸外，不进入乐谱 SVG。
export function pageNumbers(count: number, arrangement: PageArrangement = 'vertical') {
  const layer = document.createElement('span')
  layer.className = 'nk-page-numbers ' + arrangement
  layer.ariaHidden = 'true'
  layer.style.gridTemplateColumns = 'repeat(' + pageColumns(arrangement, count) + ', 1fr)'
  for (let i = 1; i <= count; i++) {
    const label = document.createElement('span')
    label.textContent = String(i)
    layer.append(label)
  }
  return layer
}

// 预览间距用排版单位计算，只在相邻纸张之间预留。
export const pageGap = (ptPerUnit: number) => 9 / ptPerUnit

// 纸张排版的各页等高。只平移屏幕副本和本次绘制的命中表，保留引擎的页序和元素序号。
export function arrangePages(svg: SVGSVGElement, fragment: LayoutResult, columns: number) {
  const starts = fragment.pages!
  const rows = Math.ceil(starts.length / columns)
  const { width, height } = svg.viewBox.baseVal
  const pageHeight = height / starts.length
  const gap = pageGap(fragment.ptPerUnit)
  const totalWidth = width * columns + gap * (columns - 1)
  const totalHeight = pageHeight * rows + gap * (rows - 1)
  const offsets = starts.map((_, i) => Math.floor(i / columns) * (pageHeight + gap))
  const sheets = document.createElement('span')
  sheets.className = 'nk-sheets'
  sheets.ariaHidden = 'true'
  sheets.style.gridTemplateColumns = 'repeat(' + columns + ', 1fr)'
  const translations = starts.map((top, i) => {
    const x = (i % columns) * (width + gap)
    const y = offsets[i] - top
    placePage(svg.firstElementChild!.children[i], { x, y })
    sheets.append(document.createElement('span'))
    return { x, y }
  })
  svg.setAttribute('viewBox', [0, 0, totalWidth, totalHeight].join(' '))
  svg.setAttribute('width', totalWidth * fragment.ptPerUnit + 'pt')
  svg.setAttribute('height', totalHeight * fragment.ptPerUnit + 'pt')
  translateHits(fragment, pageHeight, translations)
  return { sheets, offsets, gap, gridGap: gap / totalHeight * 100 + '% ' + gap / totalWidth * 100 + '%', translations, pageHeight }
}

function placePage(group: Element, { x, y }: { x: number; y: number }) {
  group.setAttribute('transform', 'translate(' + x + ' ' + y + ') ' + (group.getAttribute('transform') || ''))
}

export function translateHits(fragment: LayoutResult, pageHeight: number, translations: { x: number; y: number }[]) {
  if (!fragment.hits) return
  fragment.hits = fragment.hits.map(hit => {
    if (!hit.ink) return hit
    const [l, t, r, b] = hit.ink
    const page = Math.floor((t + b) / 2 / pageHeight)
    const { x, y } = translations[Math.min(translations.length - 1, Math.max(0, page))]
    if (!x && !y) return hit
    const m = hit.m
    return {
      ...hit,
      ink: [l + x, t + y, r + x, b + y],
      m: m && [m[0], m[1], m[2] + x, m[3], m[4], m[5] + y],
    }
  })
}

// 打印页保存原始图形，对照新页保留未变化的节点。屏幕页独有平移和交互标记。
export function updatePage(shown: Element, printed: Element, next: Element, offset: { x: number; y: number }) {
  if (printed.children.length !== next.children.length || !printed.cloneNode().isEqualNode(next.cloneNode())) {
    const copy = next.cloneNode(true) as Element
    copy.toggleAttribute('data-offscreen', shown.hasAttribute('data-offscreen'))
    placePage(copy, offset)
    shown.replaceWith(copy)
    printed.replaceWith(next)
    return
  }
  for (const [i, child] of Array.from(next.children).entries()) {
    const before = printed.children[i]
    if (before.isEqualNode(child)) continue
    shown.children[i].replaceWith(child.cloneNode(true))
    before.replaceWith(child)
  }
}
