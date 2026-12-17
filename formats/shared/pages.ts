import { check, type Report } from '../core/diagnostics.js'
import type { Paper, NotaScore } from '../core/model.js'

export const papers: Record<Extract<Paper, string>, [number, number]> = {
  A3: [297, 420],
  A4: [210, 297],
  A5: [148, 210],
  B5: [176, 250],
  Letter: [215.9, 279.4],
}
export const edges = ['top', 'right', 'bottom', 'left'] as const
export type Margins = [number, number, number, number]
export const mm = (n: number) => Number(n.toFixed(5)) + 'mm'
export const value = (s: string) => (s.endsWith('mm') ? Number(s.slice(0, -2)) : NaN)
export const length = (n: number) => n > 0 && n <= 2000
function fits(w: number, h: number, [top, right, bottom, left]: Margins) {
  return w - left - right > (10 * 25.4) / 72 && h > top + bottom
}

export function readPage(score: NotaScore, r: Report, w: number, h: number, margins?: Margins) {
  if (!length(w) || !length(h)) return r.warn('纸张尺寸无效，未导入页面设置')
  const short = Math.min(w, h),
    long = Math.max(w, h)
  const preset = (Object.keys(papers) as (keyof typeof papers)[]).find((name) => {
    const [a, b] = papers[name]
    return Math.abs(a - short) < 0.1 && Math.abs(b - long) < 0.1
  })
  if (preset) [w, h] = w > h ? [papers[preset][1], papers[preset][0]] : papers[preset]
  if (margins && (!margins.every((n) => n >= 0 && n <= 2000) || !fits(w, h, margins))) {
    r.warn('页边距无效，已恢复默认页边距')
    margins = undefined
  }
  if (!fits(w, h, margins ?? [15, 15, 15, 15])) return r.warn('纸张过小，未导入页面设置')
  score.print.paper = preset ?? { Custom: [mm(short), mm(long)] }
  if (w > h) score.print.landscape = true
  if (margins && margins.some((n) => n !== 15))
    score.print.margins = margins.map(mm) as [string, string, string, string]
}
export function geometry({ paper, landscape, margins }: NotaScore['print']) {
  if (!paper) return
  let [width, height] = typeof paper === 'string' ? papers[paper] : paper.Custom.map(value)
  if (landscape) [width, height] = [height, width]
  const inset: Margins = margins ? (margins.map(value) as Margins) : [15, 15, 15, 15]
  check(
    length(width) && length(height) && inset.every((n) => n >= 0) && fits(width, height, inset),
    '无效的纸张或页边距',
  )
  return { width, height, inset }
}
