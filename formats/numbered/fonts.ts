import type { Report } from '../core/diagnostics.js'
import type { FontRole, PrintFont, PrintFonts, NotaScore } from '../core/model.js'
import { points, fontSpec, setFont } from '../shared/fonts.js'

// JP-Word 4.0 的 Fonts 节。简谱数字是专用符号，不属于文本字体。
const jpRoles: Record<string, FontRole> = {
  Title: 'title',
  SubTitle: 'subtitle',
  WordsByAndMusicBy: 'credit',
  KeyAndMeters: 'keyMeter',
  Expression: 'expression',
  Lyric: 'lyric',
  Text: 'expression',
  AttachText1: 'expression',
}
const jpInputRoles: Record<string, FontRole> = { ...jpRoles, Intro: 'credit', SubTitle2: 'subtitle' }
export function jpFont(score: NotaScore, s: string, r: Report) {
  const field = /^(\w+)\s*=\s*(.*)$/.exec(s)
  const tag = field?.[1] ?? ''
  const key = /^AttachText\d+$/.test(tag) ? 'AttachText1' : tag
  const role = Object.hasOwn(jpInputRoles, key) ? jpInputRoles[key] : undefined
  if (!field || (tag !== 'Default' && !role)) {
    r.warn('未识别 JP-Word 字体项 ' + (field?.[1] ?? ''))
    return
  }
  const [family, mm, ...flags] = field[2].split(',').map((s) => s.trim())
  const style = flags.join('').replace(/[\[\]\s]/g, '')
  if (/[^BI]/.test(style)) r.warn('未识别 JP-Word 字体修饰')
  const font = fontSpec(
    r,
    family,
    mm ? (Number(mm) * 72) / 25.4 : undefined,
    style.includes('B'),
    style.includes('I'),
  )
  if (!role) return font
  setFont(score, role, font, r)
}
export function applyJPDefault(score: NotaScore, base?: PrintFont) {
  if (!base) return
  const fonts = (score.print.fonts ??= {})
  for (const role of Object.values(jpRoles)) fonts[role] = { ...base, ...fonts[role] }
}
export function jpFonts(fonts: PrintFonts = {}, r: Report) {
  const lines: string[] = []
  for (const [tag, role] of Object.entries(jpRoles)) {
    const font = fonts[role]
    if (!font) continue
    if (font.family?.includes(',')) r.warn('JP-Word 只写出首个字体名称')
    if (!font.family || !font.size) r.warn('JP-Word 需要完整的字族和字号，缺省项用 Arial 或 3.5 mm 补齐')
    const pt = points(font.size)
    const flags = [font.bold ? 'B' : '', font.italic ? 'I' : ''].filter(Boolean)
    lines.push(
      tag +
        ' = ' +
        (font.family?.split(',')[0] || 'Arial') +
        ', ' +
        (pt ? Number(((pt * 25.4) / 72).toFixed(6)) : 3.5) +
        (flags.length ? ', [' + flags.join(',') + ']' : ''),
    )
  }
  if (fonts.note) r.warn('JP-Word 的文本字体设置不包含简谱数字')
  return lines.length ? ['.Fonts', ...lines, ''] : []
}
