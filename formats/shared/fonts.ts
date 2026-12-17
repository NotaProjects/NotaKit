import type { Report } from '../core/diagnostics.js'
import { validFamily, type FontRole, type PrintFont, type NotaScore } from '../core/model.js'

export function points(size?: string) {
  return size ? Number(size.slice(0, -2)) : undefined
}

export function fontSpec(r: Report, family?: string, pt?: number, bold?: boolean, italic?: boolean): PrintFont {
  const font: PrintFont = {}
  if (family) {
    const clean = family.split(',').map((s) => s.trim().replace(/^(['"])(.*)\1$/, '$2'))
    if (validFamily(clean.join(', '))) font.family = clean.join(', ')
    else r.warn('字体名称无效，未导入该名称')
  }
  if (pt !== undefined) {
    if (pt >= 1 && pt <= 288) font.size = Number(pt.toFixed(4)) + 'pt'
    else r.warn('字号无法换算为 1 至 288 pt，已使用默认字号')
  }
  if (bold !== undefined) font.bold = bold
  if (italic !== undefined) font.italic = italic
  return font
}

// 目前只能为一类文字保存一套样式，有冲突时保留整谱设置或首次出现的选择。
export function setFont(score: NotaScore, role: FontRole, font: PrintFont, r: Report) {
  if (!Object.keys(font).length) return
  const fonts = (score.print.fonts ??= {})
  const before = fonts[role]
  if (
    before &&
    Object.entries(font).some(([key, value]) => {
      const existing = before[key as keyof PrintFont]
      return existing !== undefined && existing !== value
    })
  )
    r.warn('同类文字使用多种字体样式，优先保留整谱设置或首个样式')
  fonts[role] = { ...font, ...before }
}
