import type { Report } from '../core/diagnostics.js'
import type { NotaScore } from '../core/model.js'
import { mm, value, length, readPage, geometry } from '../shared/pages.js'

const abcKeys = [
  'pagewidth',
  'pageheight',
  'topmargin',
  'rightmargin',
  'botmargin',
  'leftmargin',
  'staffwidth',
  'landscape',
] as const
type ABCKey = (typeof abcKeys)[number]
export class ABCPage {
  private fields: Partial<Record<ABCKey, number>> = {}
  read(raw: string, r: Report) {
    const match = /^\s*(?:%%|I:\s*)(\w+)\s+([^%]+)/.exec(raw)
    if (!match || !abcKeys.includes(match[1] as ABCKey)) return false
    const tag = match[1] as ABCKey,
      s = match[2].trim()
    if (tag === 'landscape' && /^(1|0|true|false|yes|no)$/i.test(s)) {
      this.fields.landscape = Number(/^(1|true|yes)$/i.test(s))
      return true
    }
    const n = /^(\d+(?:\.\d+)?)\s*(mm|cm|pt|in)?$/.exec(s)
    if (!n || tag === 'landscape') r.warn('未识别 ABC 页面参数 ' + tag)
    else this.fields[tag] = Number(n[1]) * { mm: 1, cm: 10, pt: 25.4 / 72, in: 25.4 }[n[2] || 'pt']!
    return true
  }
  apply(score: NotaScore, r: Report) {
    const { staffwidth, ...fields } = this.fields
    if (staffwidth !== undefined) {
      if (length(staffwidth)) score.print.width = mm(staffwidth)
      else r.warn('未导入无效的 ABC 谱行宽度')
    }
    if (!Object.keys(fields).length) return
    let { pagewidth: w = 210, pageheight: h = 297, landscape } = fields
    if (!fields.pagewidth || !fields.pageheight) r.warn('ABC 未指定完整纸张尺寸，缺少的边按 A4 补齐')
    if (landscape && w < h) [w, h] = [h, w]
    readPage(score, r, w, h, [
      fields.topmargin ?? 15,
      fields.rightmargin ?? 15,
      fields.botmargin ?? 15,
      fields.leftmargin ?? 15,
    ])
  }
}

export function abcPage(print: NotaScore['print']) {
  const lines: string[] = []
  const page = geometry(print)
  if (page) {
    const { width, height, inset } = page
    for (const [i, n] of [width, height, ...inset].entries())
      lines.push('%%' + abcKeys[i] + ' ' + Number((n / 10).toFixed(7)) + 'cm')
  }
  if (print.width) lines.push('%%staffwidth ' + Number((value(print.width) / 10).toFixed(7)) + 'cm')
  return lines
}
