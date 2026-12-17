import { supported, check, type Report } from '../core/diagnostics.js'
import { events, notes, type NotaScore, type Note, type Event } from '../core/model.js'
import { alter, meterText, lengthOf } from '../core/theory.js'
import { Writer } from '../core/writer.js'
import { barText, wrap, lyricLines, textHeader } from '../shared/text.js'
import { abcFonts } from './fonts.js'
import { abcPage } from './pages.js'
import { navigation, signs } from './symbols.js'

function pitch(n: Note, k: string, state: Map<string, number>) {
  const { step, octave, alter: a } = n.pitch
  const sign = (state.get(step) ?? alter(k, step)) === a ? '' : ['__', '_', '=', '^', '^^'][a + 2]
  state.set(step, a)
  return sign + (octave >= 5 ? step.toLowerCase() + "'".repeat(octave - 5) : step + ','.repeat(4 - octave))
}

export function write(score: NotaScore, r: Report) {
  const w = new Writer(score, r),
    m = w.m
  for (const span of w.spans) w.warn('未导出 ABC 范围记号 ' + span.name)
  const endings = new Map<number, string>()
  const stops = new Set<number>()
  for (const { kind: k } of m.marks)
    if ('Ending' in k) {
      endings.set(k.Ending.start, '[' + k.Ending.passes.join(','))
      stops.add(k.Ending.end)
    }
  const lines = ['X:1', ...abcPage(score.print), ...abcFonts(score.print.fonts, r)]
  for (const [tag, s] of [
    ['T', score.title],
    ...(score.subtitle?.split(/\r?\n/).map((s) => ['T', s]) ?? []),
    ['C', score.composer],
  ])
    if (s) {
      check(!s.includes('%'), 'ABC 谱头不能包含 %')
      lines.push(tag + ':' + textHeader(s))
    }
  if (m.boundaries.some((b) => b.flow === 'Line')) lines.push('I:linebreak $')
  for (const line of score.credit?.split(/\r?\n/) ?? [])
    if (line) lines.push((/^[ZORNSH]:/.test(line) ? '' : 'N:') + line.replaceAll('%', '\\%'))
  if (score.lyricist) lines.push('N:作词 ' + textHeader(score.lyricist))
  if (score.arranger) lines.push('N:编曲 ' + textHeader(score.arranger))
  if (w.tempo) {
    const d = { unit: parseInt(w.tempoUnit), dots: w.tempoUnit.split('.').length - 1 }
    const denominator = d.unit * 2 ** d.dots
    lines.push('Q:' + Math.round(lengthOf(d) * denominator) + '/' + denominator + '=' + w.tempo)
  }
  lines.push('M:' + (m.meter === 'free' ? 'none' : meterText(m.meter)), 'L:1/4', 'K:' + m.key)
  const voices = m.parts.flatMap((p) => p.voices)
  if (voices.length > 1) w.warn('ABC 按声部输出，未保留分部组合')
  voices.forEach((v, index) => {
    const clef = m.parts.flatMap((p) => p.staves).find((s) => s.id === v.staff)?.clef
    if (voices.length > 1 || clef !== 'Treble') lines.push('V:' + (index + 1) + ' clef=' + clef?.toLowerCase())
    const tokens = [barText(w, 0, 'abc')],
      slots: Event[] = []
    let k = m.key
    const state = new Map<string, number>()
    m.measures.forEach((bar, i) => {
      r.location = { measure: i + 1, voice: String(index + 1) }
      const house = endings.get(m.boundaries[i].id)
      if (house) tokens.push(house)
      if (bar.key) {
        k = bar.key
        tokens.push('[K:' + k + ']')
      }
      if (bar.meter) tokens.push('[M:' + meterText(bar.meter) + ']')
      if (!house || m.boundaries[i].line !== 'Hidden') state.clear()
      const seq = bar.voices[v.id]
      supported(seq?.length, 'ABC 暂不支持空声部小节')
      for (const { Event: e, triplet } of events(seq)) {
        supported(
          !e.before.some((g, j) => w.closes.has(g.id) || (j > 0 && w.opens.has(g.id))),
          'ABC 无法保留倚音组内部的弧线端点',
        )
        if (e.kind === 'BarRest') {
          tokens.push('Z')
          continue
        }
        supported(e.kind !== 'Rhythm', 'ABC 无法保留节奏符头')
        const ns = notes(e)
        if (ns.length) slots.push(e)
        const before = e.before.length
          ? '('.repeat(w.opens.get(e.before[0].id) ?? 0) +
            '{' +
            e.before.map((g) => pitch(notes(g)[0], k, state)).join('') +
            '}'
          : ''
        const chord = ns.map((n) => pitch(n, k, state)).join('')
        const base = ns.length > 1 ? '[' + chord + ']' : chord || (e.kind === 'Skip' || e.hidden ? 'x' : 'z')
        if (e.hidden) w.warn('隐藏休止转为不可见占位')
        let num = lengthOf(e.duration!) * 4,
          den = 1
        while (!Number.isInteger(num) && den <= 512) {
          num *= 2
          den *= 2
        }
        tokens.push(
          (w.points.get(e.id) ?? [])
            .map((p) => {
              if (p.name === 'text' || p.name === 'chord')
                return '"' + (p.name === 'text' ? (p.args[1] === 'below' ? '_' : '^') : '') + p.args[0] + '"'
              const alias = Object.keys(signs).find((k) => signs[k] === p.name)
              if (alias) return '!' + alias + '!'
              w.warn('未导出 ABC 记号 ' + p.name)
              return ''
            })
            .join('') +
            (triplet === 1 ? '(3' : '') +
            before +
            wrap(w, e, base + (num === 1 ? '' : num) + (den === 1 ? '' : '/' + den), 'abc'),
        )
      }
      if (!index)
        for (const name of w.jumps.get(bar.id) ?? []) {
          const sign = Object.keys(navigation).find((k) => navigation[k] === name)
          if (sign) tokens.push('!' + sign + '!')
          else w.warn('未导出 ABC 跳转 ' + name)
        }
      const boundary = m.boundaries[i + 1]
      if (boundary.line === 'Hidden' && endings.has(boundary.id)) {
        if (boundary.flow === 'Line') w.warn('小节内部的房号换行无法写出')
        return
      }
      const barline = barText(w, i + 1, 'abc')
      if (stops.has(boundary.id) && barline === '|' && !endings.has(boundary.id) && i + 1 < m.measures.length) {
        tokens.push('||')
        w.warn('房号结束处的普通小节线改为双小节线')
      } else tokens.push(barline)
      if (boundary.flow === 'Line') tokens.push('$')
    })
    lines.push(tokens.join(' ').trim(), ...lyricLines(w, slots, 'abc'))
  })
  return lines.join('\n')
}
