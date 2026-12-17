import { embeddedFonts } from './fonts'
import type { LayoutResult } from './layout'

export function element<T extends keyof SVGElementTagNameMap>(tag: T, attrs: Record<string, string | number>) {
  const node = document.createElementNS('http://www.w3.org/2000/svg', tag)
  for (const [name, value] of Object.entries(attrs)) node.setAttribute(name, String(value))
  return node
}

// 输入来自本地排版引擎。附加内容统一放在末尾，保留命中表的先序号。
export function scoreSvg(fragment: LayoutResult) {
  const parsed = new DOMParser().parseFromString(fragment.svg, 'image/svg+xml')
  if (parsed.documentElement.localName !== 'svg') throw Error('生成的谱面无效')
  return document.importNode(parsed.documentElement, true) as unknown as SVGSVGElement
}

export async function standalone(svg: SVGSVGElement) {
  const copy = svg.cloneNode(true) as SVGSVGElement
  const { css, license } = await embeddedFonts(copy)
  if (css) {
    const style = element('style', {})
    style.textContent = css
    const metadata = element('metadata', {})
    metadata.textContent = license
    copy.prepend(style, metadata)
  }
  return new XMLSerializer().serializeToString(copy)
}
