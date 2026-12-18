import { supported, check, type Report } from './diagnostics.js'
import {
  validFamily,
  events,
  notes,
  firstEvent,
  type NotaScore,
  type Fraction,
  type Point,
  type Span,
  type Music,
} from './model.js'

export class Writer {
  tempoUnit = '4'
  expression = ''
  tempo?: string
  m: Music

  fixedText = new Map<number, { voice: number; time: Fraction; args: string[] }[]>()
  points = new Map<number, Point[]>()
  spans: Span[] = []
  fingers = new Map<number, string>()
  extensions = new Map<number, Map<number, string>>()
  lyrics = new Map<number, Map<number, string>>()
  syllables = new Map<number, Map<number, string>>()
  starts = new Set<number>()
  stops = new Set<number>()
  endings = new Map<number, number>()
  endingStops = new Set<number>()
  jumps = new Map<number, string[]>()
  opens = new Map<number, number>()
  closes = new Map<number, number>()
  report: Report
  constructor(score: NotaScore, r: Report) {
    this.report = r
    supported('Music' in score.body, '独立符号谱无法导出为乐曲')
    const m = (this.m = score.body.Music as Music)
    supported(m.measures.length, '空谱无法导出')
    for (const font of Object.values(score.print.fonts ?? {})) {
      if (font.family !== undefined) check(validFamily(font.family), '字体名称无效')
      if (font.size !== undefined) {
        const n = Number(font.size.slice(0, -2))
        check(/^\d+(\.\d+)?pt$/.test(font.size) && n >= 1 && n <= 288, '字号应为 1 至 288 pt')
      }
    }
    if (
      score.print.hide.length ||
      (score.print.bar_numbers && score.print.bar_numbers !== 'system') ||
      (score.print.lines && score.print.lines !== 'phrase') ||
      (score.print.width && r.format!=='abc') ||
      (score.print.line_gap && !['musicxml','mxl'].includes(r.format)) ||
      (m.staff_groups.length && !['musicxml', 'mxl', 'fanqie', 'jpwabc'].includes(r.format)) ||
      m.groups.length ||
      (r.format === 'abc' && m.boundaries.some((b) => b.flow === 'Page'))
    )
      this.warn('未保留印刷设置、分组或换行')
    for (const { kind: k } of m.marks) {
      if ('Point' in k) {
        const point = k.Point
        if (point.name === 'text' && point.args[1] === 'below' && ['fanqie', 'jpwabc'].includes(r.format))
          this.warn('简谱未保留文字的下方位置')
        if (
          'Fixed' in point.anchor &&
          point.name === 'text' &&
          typeof point.scope === 'object' &&
          'Voice' in point.scope &&
          (r.format === 'musicxml' || r.format === 'mxl')
        ) {
          const [bar, time] = point.anchor.Fixed
          const list = this.fixedText.get(bar) ?? []
          list.push({ voice: point.scope.Voice, time, args: point.args })
          this.fixedText.set(bar, list)
          continue
        }
        const id =
          'Before' in point.anchor ? point.anchor.Before : 'After' in point.anchor ? point.anchor.After : undefined
        if (!id) {
          this.warn('未导出固定位置记号 ' + point.name)
          continue
        }
        if (point.name === 'tempo' && id === firstEvent(m)?.id) {
          this.tempo = point.args[0]
          this.tempoUnit = point.args[1]?.replace('unit=', '') || '4'
        } else if (
          point.name === 'text' &&
          id === firstEvent(m)?.id &&
          ['fanqie', 'jpwabc'].includes(r.format) &&
          !this.expression
        ) {
          this.expression = point.args[0]
        } else {
          const list = this.points.get(id) ?? []
          list.push(point)
          this.points.set(id, list)
        }
      } else if ('Finger' in k) {
        if (r.format === 'musicxml' || r.format === 'mxl') this.fingers.set(k.Finger.note, k.Finger.text)
        else this.warn('未导出指法')
      } else if ('Lyric' in k) {
        const l = k.Lyric,
          map = this.lyrics.get(l.start) ?? new Map()
        map.set(l.verse, l.text)
        this.lyrics.set(l.start, map)
        if (l.end && ['musicxml', 'mxl', 'abc'].includes(r.format)) {
          for (const [id, kind] of [
            [l.start, 'start'],
            [l.end, 'stop'],
          ] as const) {
            const map = this.extensions.get(id) ?? new Map()
            map.set(l.verse, kind)
            this.extensions.set(id, map)
          }
        } else if (l.end) this.warn('未保留歌词延长')
        if (l.position) {
          if (['musicxml', 'mxl'].includes(r.format) && ['single', 'begin', 'middle', 'end'].includes(l.position)) {
            const syllables = this.syllables.get(l.start) ?? new Map<number, string>()
            syllables.set(l.verse, l.position)
            this.syllables.set(l.start, syllables)
          } else this.warn('未保留歌词位置')
        }
      } else if ('Ending' in k && ['musicxml', 'mxl', 'abc'].includes(r.format)) continue
      else if ('Ending' in k && r.format === 'fanqie' && k.Ending.passes.length === 1) {
        this.endings.set(k.Ending.start, k.Ending.passes[0])
        this.endingStops.add(k.Ending.end)
      } else if ('Navigation' in k && r.format === 'abc' && 'End' in k.Navigation.anchor) {
        const id = k.Navigation.anchor.End
        this.jumps.set(id, [...(this.jumps.get(id) ?? []), k.Navigation.name])
      } else if ('Tie' in k) {
        this.starts.add(k.Tie.from)
        this.stops.add(k.Tie.to)
      } else if ('Range' in k && ['slur', 'phrase'].includes(k.Range.name)) {
        if (k.Range.name === 'phrase') this.warn('目标格式用圆滑线表示乐句线，保留弧线端点')
        this.opens.set(k.Range.start, (this.opens.get(k.Range.start) ?? 0) + 1)
        this.closes.set(k.Range.end, (this.closes.get(k.Range.end) ?? 0) + 1)
      } else if ('Range' in k) this.spans.push(k.Range)
      else this.warn('未导出标记 ' + Object.keys(k)[0])
    }
    for (const [i, bar] of m.measures.entries()) {
      r.location = { measure: i + 1 }
      for (const seq of Object.values(bar.voices))
        for (const { Event: e, bracket } of events(seq, r.format === 'musicxml' || r.format === 'mxl')) {
          if (bracket != null && !['musicxml', 'mxl'].includes(r.format)) this.warn('未保留连音组括号设置')
          supported(
            typeof e.kind === 'object' || ['Rest', 'Rhythm', 'Skip', 'BarRest'].includes(e.kind),
            '无法保留该事件 ' + e.kind,
          )
          supported(
            (!e.before.length && !e.after.length) ||
              (['musicxml', 'mxl'].includes(r.format) &&
                [...e.before, ...e.after].every((g) => notes(g).length === 1)) ||
              ((r.format === 'fanqie' || (['abc', 'jpwabc'].includes(r.format) && !e.after.length)) &&
                [...e.before, ...e.after].every(
                  (a) => notes(a).length === 1 && a.duration?.unit === 8 && !a.duration.dots,
                )),
            '暂不支持导出倚音',
          )
          if (
            !['musicxml', 'mxl'].includes(r.format) &&
            notes(e).some((n) => n.head !== 'normal' || n.accidental !== 'Auto')
          )
            this.warn('未保留特殊符头或提示变音记号')
        }
    }
    r.location = {}
  }
  warn(s: string) {
    this.report.warn(s)
  }
}
