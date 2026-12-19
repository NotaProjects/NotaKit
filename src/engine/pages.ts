import { element } from './svg'

// 原始纸张组只保存在打印页。导出或解绑时才按原顺序拷贝，避免每次编辑维护第三份图形。
export function preparePrint(svg: SVGSVGElement, starts?: number[]) {
  const pages = printPages(svg, starts)
  function snapshot() {
    const copy = svg.cloneNode(true) as SVGSVGElement
    if (pages.length > 1) {
      for (const sheet of pages) copy.firstElementChild!.append(sheet.firstElementChild!.cloneNode(true))
    }
    return copy
  }
  return { pages, snapshot }
}

function printPages(svg: SVGSVGElement, starts?: number[]) {
  if (!starts || starts.length < 2) return [svg]
  const groups = Array.from(svg.firstElementChild!.children)
  if (groups.length !== starts.length) throw Error('谱页数量与排版不一致')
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
    page.append(groups[i])
    return page
  })
}
