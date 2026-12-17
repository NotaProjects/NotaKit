import { element } from './svg'

// 打印和单页导出共用各页自己的视框，避免把跨页的内容缩到同一页。
export function printPages(svg: SVGSVGElement, starts?: number[]) {
  if (!starts || starts.length < 2) return [svg]
  const box = svg.viewBox.baseVal
  const scale = parseFloat(svg.getAttribute('width')!) / box.width
  return starts.map((start, i) => {
    const end = starts[i + 1] ?? box.y + box.height
    const top = i === 0 ? box.y : start
    const page = element('svg', {
      width: svg.getAttribute('width')!,
      height: (end - top) * scale + 'pt',
      viewBox: [box.x, top, box.width, end - top].join(' '),
      overflow: 'hidden',
    })
    if (svg.dataset.paper) page.dataset.paper = svg.dataset.paper
    const group = svg.firstElementChild?.children[i]
    if (group) page.append(group.cloneNode(true))
    return page
  })
}
