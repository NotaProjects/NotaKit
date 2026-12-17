import type { Report } from '../core/diagnostics.js'
import type { NotaScore } from '../core/model.js'
import { papers, edges, readPage, geometry, type Margins } from '../shared/pages.js'

// 番茄的边距用页面坐标。A4、A5 各有固定的绘图网格。
const fanqieSizes = { A4: [1000, 1415], A5: [840, 1193] } as const
function fanqieUnits(name: keyof typeof fanqieSizes, landscape: boolean) {
  const [w, h] = papers[name]
  const [x, y] = fanqieSizes[name]
  const [horizontal, vertical] = landscape ? [h / y, w / x] : [w / x, h / y]
  return [vertical, horizontal, vertical, horizontal]
}

// 整页打印按页面的绘图单位换算字号，无纸张参数的片段按 CSS px 处理。
export function fanqiePointScale({ paper, landscape }: NotaScore['print']) {
  return paper === 'A4' || paper === 'A5' ? (fanqieUnits(paper, !!landscape)[0] * 72) / 25.4 : 72 / 96
}

export function readFanqiePage(score: NotaScore, config: Record<string, unknown>, r: Report) {
  if (!config.page && !edges.some((e) => config['margin_' + e] != null)) return
  const match = /^(A4|A5)(_horizontal)?$/.exec(String(config.page ?? 'A4'))
  if (!match) return r.warn('番茄纸张类型无法识别')
  const name = match[1] as keyof typeof fanqieSizes
  const [w, h] = papers[name]
  const scale = fanqieUnits(name, !!match[2])
  const inset = edges.map((e, i) => Number(config['margin_' + e] ?? 80) * scale[i]) as Margins
  readPage(score, r, match[2] ? h : w, match[2] ? w : h, inset)
}
export function fanqiePage(print: NotaScore['print'], r: Report) {
  const page = geometry(print)
  const config: Record<string, string> = {}
  if (!page) return config
  const { paper, landscape } = print
  if (paper !== 'A4' && paper !== 'A5') {
    r.warn('番茄项目仅支持 A4、A5 及对应横向纸张，未导出页面设置')
    return config
  }
  config.page = paper + (landscape ? '_horizontal' : '')
  const scale = fanqieUnits(paper, !!landscape)
  edges.forEach((e, i) => {
    config['margin_' + e] = String(Number((page.inset[i] / scale[i]).toFixed(6)))
  })
  return config
}

// Paper 的后四项沿用 NotaScore 的上、右、下、左顺序。JP-Word 原软件的顺序尚未核实。
function jpMarginWarning(r: Report, margins: Margins) {
  if (new Set(margins).size > 1) r.warn('JP-Word 的四个页边距按上、右、下、左处理，请核对不等边距的位置')
}
export function readJPPage(score: NotaScore, s: string, r: Report) {
  const field = /^Paper\s*=\s*([^/]+)/i.exec(s)
  if (!field) {
    r.warn('未导入 JP-Word 的其他排版选项')
    return
  }
  const values = field[1].split(',').map((item) => (item.trim() ? Number(item) : NaN))
  const [width, height, top, right, bottom, left] = values
  const inset: Margins = [top, right, bottom, left]
  if (values.length === 6) jpMarginWarning(r, inset)
  else if (values.length !== 2) r.warn('未识别 JP-Word 的页边距')
  readPage(score, r, width, height, values.length === 6 ? inset : undefined)
}
export function jpPage(print: NotaScore['print'], r: Report) {
  const page = geometry(print)
  if (!page) return []
  jpMarginWarning(r, page.inset)
  return ['.Options', 'Paper = ' + [page.width, page.height, ...page.inset].join(', '), '']
}
