import type { Report } from '../core/diagnostics.js'
import type { FontRole, PrintFonts, NotaScore } from '../core/model.js'
import { points, fontSpec, setFont } from '../shared/fonts.js'

const abcRoles: Record<string, FontRole> = {
  titlefont: 'title',
  subtitlefont: 'subtitle',
  composerfont: 'credit',
  vocalfont: 'lyric',
  annotationfont: 'expression',
  tempofont: 'expression',
}
export function abcFont(score: NotaScore, s: string, r: Report) {
  const match = /^(\w+font)\s+(.+?)\s*$/.exec(s)
  if (!match) return false
  const [, tag, text] = match
  if (!Object.hasOwn(abcRoles, tag)) {
    r.warn('未导入 ABC 字体指令 ' + tag)
    return true
  }
  const size = /\s+(\d+(?:\.\d+)?|\*)$/.exec(text)
  let family = (size ? text.slice(0, size.index) : text).trim()
  const style = /[- ](Bold[ -]?(?:Italic|Oblique)|Italic|Oblique|Bold|Regular)$/i.exec(family)?.[1] ?? ''
  if (style) family = family.slice(0, -style.length).replace(/[- ]$/, '')
  const bold = /bold/i.test(style),
    italic = /italic|oblique/i.test(style)
  setFont(
    score,
    abcRoles[tag],
    fontSpec(
      r,
      family === '*' ? undefined : family,
      size && size[1] !== '*' ? Number(size[1]) : undefined,
      style ? bold : undefined,
      style ? italic : undefined,
    ),
    r,
  )
  return true
}
export function abcFonts(fonts: PrintFonts = {}, r: Report) {
  const lines: string[] = []
  for (const [tag, role] of Object.entries(abcRoles)) {
    const font = fonts[role]
    if (!font) continue
    const style =
      (font.bold ? 'Bold' : '') + (font.italic ? 'Italic' : '') ||
      (font.bold === false || font.italic === false ? 'Regular' : '')
    let family = font.family || '*'
    if (family.includes(',')) {
      r.warn('ABC 只写出首个字体名称')
      family = family.split(',')[0]
    }
    if (style && !font.family) {
      r.warn('ABC 的字形修饰需要字体名称，已用 Times 补齐')
      family = 'Times'
    }
    if (style) family += '-' + style
    lines.push('%%' + tag + ' ' + family + ' ' + (points(font.size) ?? '*'))
  }
  if (fonts.note || fonts.keyMeter) r.warn('ABC 不保留简谱数字和调拍号字体')
  return lines
}
