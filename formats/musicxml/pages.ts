import { check, type Report } from '../core/diagnostics.js'
import type { NotaScore } from '../core/model.js'
import { edges, mm, value, length, readPage, geometry, type Margins } from '../shared/pages.js'
import type { Element } from './xml.js'

export function readXMLPage(root: Element, score: NotaScore, r: Report) {
  const defaults = root.get('defaults')
  const scaling = defaults?.get('scaling')
  let unit = 7 / 40
  if (scaling) {
    const n = Number(scaling.value('millimeters')) / Number(scaling.value('tenths'))
    if (length(n * 10) && n >= 0.000001) {
      unit = n
      score.print.line_gap = mm(unit * 10)
    } else r.warn('MusicXML 缩放无效，按 40 tenths 对应 7 mm 换算')
  }
  let page = defaults?.get('page-layout')
  for (const part of root.all('part'))
    for (const bar of part.all('measure')) {
      const local = bar.get('print')?.get('page-layout')
      if (!local) continue
      if (!page) page = local
      else r.warn('未保留曲中局部页面设置')
    }
  if (!page) return
  const margins = page.all('page-margins')
  const selected =
    margins.find((m) => !m.attrs.type || m.attrs.type === 'both') ??
    margins.find((m) => m.attrs.type === 'odd') ??
    margins[0]
  if (margins.length > 1 || (selected?.attrs.type && selected.attrs.type !== 'both'))
    r.warn('奇偶页使用同一组页边距')
  const inset = selected
    ? (edges.map((side) => Number(selected.value(side + '-margin') || NaN) * unit) as Margins)
    : undefined
  readPage(score, r, Number(page.value('page-width')) * unit, Number(page.value('page-height')) * unit, inset)
}

export function xmlPage(print: NotaScore['print']) {
  const page = geometry(print)
  if (!page && !print.line_gap) return ''
  const gap = print.line_gap ? value(print.line_gap) : 1.75
  check(length(gap), '无效的线距')
  const xml =
    '<scaling><millimeters>' + Number((gap * 4).toFixed(8)) + '</millimeters><tenths>40</tenths></scaling>'
  if (!page) return xml
  const measure = (key: string, v: number) =>
    '<' + key + '>' + Number(((v * 10) / gap).toFixed(8)) + '</' + key + '>'
  const {
    width,
    height,
    inset: [top, right, bottom, left],
  } = page
  return (
    xml +
    '<page-layout>' +
    measure('page-height', height) +
    measure('page-width', width) +
    '<page-margins type="both">' +
    measure('left-margin', left) +
    measure('right-margin', right) +
    measure('top-margin', top) +
    measure('bottom-margin', bottom) +
    '</page-margins></page-layout>'
  )
}
