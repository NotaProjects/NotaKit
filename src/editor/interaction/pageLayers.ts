import type { Fragment } from '../../engine/layout'
import { element } from '../../engine/svg'
import type { Target } from './geometry'

export interface HitLayer {
  svg: SVGElement
  node: (el: number) => SVGElement
}

type Bind = (layer: HitLayer, fragment: Fragment) => Target[]

// 各页的交互层按原页序放在谱面之后，坐标与整张屏幕 SVG 相同。
// 只在绑定期间索引当前页的图元，避免重新扫描其他页及已添加的点击框。
export class PageLayers {
  private pages: { overlay: SVGGElement; targets: Target[]; start: number }[] = []

  clear() {
    this.pages = []
  }

  update(svg: SVGSVGElement, fragment: Fragment, bind: Bind) {
    const { pageOffsets, updatedPage } = fragment
    if (updatedPage === undefined) this.clear()
    if (!pageOffsets) {
      const nodes = svg.querySelectorAll<SVGElement>('*')
      return bind({ svg, node: el => nodes[el] }, fragment)
    }
    const root = svg.firstElementChild!
    for (const [i, { hit, el }] of pageOffsets.entries()) {
      const old = this.pages[i]
      if (updatedPage !== undefined && updatedPage !== i) {
        if (hit !== old.start) {
          for (const target of old.targets) {
            if (target.system >= 0) target.system += hit - old.start
          }
          old.start = hit
        }
        continue
      }
      const group = root.children[i] as SVGElement
      const nodes = group.querySelectorAll<SVGElement>('*')
      const overlay = old?.overlay ?? element('g', { class: 'nk-hit-layer' })
      overlay.replaceChildren()
      const hits = fragment.hits.slice(hit, pageOffsets[i + 1]?.hit)
      const targets = bind({ svg: overlay, node: n => n === el ? group : nodes[n - el - 1] }, { ...fragment, hits })
      if (!old) svg.append(overlay)
      this.pages[i] = { overlay, targets, start: hit }
    }
    return this.pages.flatMap(p => p.targets)
  }
}
