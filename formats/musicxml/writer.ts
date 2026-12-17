import { supported, check, type Report } from '../core/diagnostics.js'
import {
  events,
  notes,
  type NotaScore,
  type Event,
  type Meter,
  type Line,
  type Point,
} from '../core/model.js'
import { dynamics, fifths, lengthOf } from '../core/theory.js'
import { Writer } from '../core/writer.js'
import { clefs, styles, types, heads, symbols } from './symbols.js'
import { gcd } from './timing.js'
import { xmlFonts } from './fonts.js'
import { escapeXML as esc } from './xml.js'

function tempoTag(unit: string, value: string) {
  const name = types[Math.log2(parseInt(unit))]
  return (
    '<metronome><beat-unit>' +
    name +
    '</beat-unit>' +
    '<beat-unit-dot/>'.repeat(unit.split('.').length - 1) +
    '<per-minute>' +
    esc(value) +
    '</per-minute></metronome>'
  )
}

function directionXML(body: string, voice: number, staff: number, placement?: string, offset?: number) {
  const side = placement === 'below' || placement === 'above' ? ' placement="' + placement + '"' : ''
  return (
    '<direction' +
    side +
    '><direction-type>' +
    body +
    '</direction-type>' +
    (offset === undefined ? '' : '<offset>' + offset + '</offset>') +
    '<voice>' +
    voice +
    '</voice>' +
    (staff ? '<staff>' + staff + '</staff>' : '') +
    '</direction>'
  )
}
function directionBody(p: Point) {
  if (dynamics.includes(p.name)) return '<dynamics><' + p.name + '/></dynamics>'
  if (p.name === 'text') return '<words>' + esc(p.args[0]) + '</words>'
  if (p.name === 'tempo') return tempoTag(p.args[1]?.slice(5) || '4', p.args[0])
  return ''
}

function timeXML(mt: Meter) {
  if (mt === 'none') return ''
  if (mt === 'free') return '<time><senza-misura/></time>'
  return (
    '<time><beats>' + mt.fixed.groups.join('+') + '</beats><beat-type>' + mt.fixed.unit + '</beat-type></time>'
  )
}
function boundary(line: Line, left: boolean, ending: string) {
  const loc = left ? 'left' : 'right'
  let body = ''
  if (typeof line === 'object') {
    if (left && line.Repeat.start) body = '<repeat direction="forward"/>'
    if (!left && line.Repeat.end) body = '<repeat direction="backward" times="' + line.Repeat.end + '"/>'
  } else if (!left && line !== 'Single' && line !== 'Omitted')
    body = '<bar-style>' + Object.keys(styles).find((k) => styles[k] === line) + '</bar-style>'
  if (ending) body = body.startsWith('<repeat') ? ending + body : body + ending
  return body ? '<barline location="' + loc + '">' + body + '</barline>' : ''
}
function xmlMarks(w: Writer, e: Event) {
  let result = ''
  for (const p of w.points.get(e.id) ?? []) {
    if (directionBody(p) || p.name === 'toClef') continue
    if (p.name === 'fermata' || p.name === 'fermataBelow')
      result += '<fermata type="' + (p.name === 'fermata' ? 'upright' : 'inverted') + '"/>'
    else if (p.name === 'arpeggio') result += '<arpeggiate/>'
    else {
      let found = false
      for (const [group, names] of Object.entries(symbols)) {
        const tag = Object.keys(names).find((k) => names[k] === p.name)
        if (tag) {
          result += '<' + group + '><' + tag + '/></' + group + '>'
          found = true
          break
        }
      }
      if (!found) w.warn('未导出记号 ' + p.name)
    }
  }
  return result
}
function tupletStart(level: number, show?: boolean | null) {
  const bracket = show == null ? '' : show ? ' bracket="yes"' : ' bracket="no"'
  return `<tuplet type="start" number="${level}"${bracket}/>`
}
function eventXML(
  w: Writer,
  e: Event,
  n: number,
  voice: number,
  staff: number,
  depth: number,
  beam: string,
  slurs: string,
  grace = '',
  tupletTags = '',
) {
  const common = '<duration>' + n + '</duration>',
    v = '<voice>' + voice + '</voice>',
    st = staff ? '<staff>' + staff + '</staff>' : ''
  if (e.kind === 'Skip') return '<forward>' + common + v + st + '</forward>'
  const d = e.duration
  const type = d ? '<type>' + types[Math.log2(d.unit)] + '</type>' + '<dot/>'.repeat(d.dots) : ''
  const ns = notes(e)
  return (ns.length ? ns : [undefined])
    .map((note, i) => {
      const p = note?.pitch
      const head = p
        ? '<pitch><step>' +
          p.step +
          '</step>' +
          (p.alter ? '<alter>' + p.alter + '</alter>' : '') +
          '<octave>' +
          p.octave +
          '</octave></pitch>'
        : e.kind === 'Rhythm'
          ? '<unpitched/>'
          : e.kind === 'BarRest'
            ? '<rest measure="yes"/>'
            : '<rest/>'
      const ties: string[] = []
      if (note && w.stops.has(note.id)) ties.push('stop')
      if (note && w.starts.has(note.id)) ties.push('start')
      let notation = ties.map((t) => '<tied type="' + t + '"/>').join('')
      if (!i) notation += slurs + xmlMarks(w, e)
      if (note && w.fingers.has(note.id))
        notation += '<technical><fingering>' + esc(w.fingers.get(note.id)!) + '</fingering></technical>'
      const accidental =
        note && note.accidental !== 'Auto'
          ? ['flat-flat', 'flat', 'natural', 'sharp', 'double-sharp'][note.pitch.alter + 2]
          : undefined
      const headName =
        note && note.head !== 'normal' ? Object.keys(heads).find((k) => heads[k] === note.head) : undefined
      if (note && note.head !== 'normal' && !headName) w.warn('未导出符头 ' + note.head)
      if (!i) notation += tupletTags
      const ratio = depth
        ? `<time-modification><actual-notes>${3 ** depth}</actual-notes><normal-notes>${2 ** depth}</normal-notes></time-modification>`
        : ''
      const lyrics = w.lyrics.get(e.id),
        ext = w.extensions.get(e.id)
      const words = i
        ? ''
        : Array.from(
            new Set([...(lyrics?.keys() ?? []), ...(ext?.keys() ?? [])]),
            (verse) =>
              '<lyric number="' +
              verse +
              '">' +
              (w.syllables.get(e.id)?.has(verse) ? '<syllabic>' + w.syllables.get(e.id)!.get(verse) + '</syllabic>' : '') +
              (lyrics?.has(verse) ? '<text>' + esc(lyrics.get(verse)!) + '</text>' : '') +
              (ext?.has(verse) ? '<extend type="' + ext.get(verse) + '"/>' : '') +
              '</lyric>',
          ).join('')
      return (
        (e.hidden ? '<note print-object="no">' : '<note>') +
        grace +
        (i ? '<chord/>' : '') +
        head +
        (grace ? '' : common) +
        ties.map((t) => '<tie type="' + t + '"/>').join('') +
        v +
        type +
        (accidental
          ? '<accidental' +
            (note?.accidental === 'Courtesy' ? ' cautionary="yes"' : '') +
            '>' +
            accidental +
            '</accidental>'
          : '') +
        ratio +
        (headName ? '<notehead>' + headName + '</notehead>' : '') +
        st +
        (!i && beam ? '<beam number="1">' + beam + '</beam>' : '') +
        (notation ? '<notations>' + notation + '</notations>' : '') +
        words +
        '</note>'
      )
    })
    .join('')
}
export function writeXML(score: NotaScore, r: Report) {
  const w = new Writer(score, r),
    m = w.m
  // 嵌套三连音再细分三份，固定文字的拍位也使用同一刻度。
  const nested = m.measures.some(bar => Object.values(bar.voices).some(seq =>
    seq.some(n => 'Tuplet' in n && n.Tuplet.children.some(c => 'Tuplet' in c))))
  let scale = nested ? 3 : 1
  for (const list of w.fixedText.values())
    for (const { time } of list) {
      const factor = time.den / gcd(time.den, 1536 * scale)
      if (scale * factor <= 10000000 / 65536) scale *= factor
    }
  const out = ['<?xml version="1.0" encoding="UTF-8"?>', '<score-partwise version="4.0">']
  if (score.title) out.push('<work><work-title>' + esc(score.title) + '</work-title></work>')
  if (score.subtitle) out.push('<movement-title>' + esc(score.subtitle) + '</movement-title>')
  out.push('<identification>')
  for (const role of ['composer', 'lyricist', 'arranger', 'credit'] as const)
    if (score[role]) out.push('<creator type="' + role + '">' + esc(score[role]!) + '</creator>')
  out.push('</identification>', xmlFonts(score, r), '<part-list>')
  const endings = new Map<number, string>()
  const stops = new Map<number, string>()
  for (const { kind: k } of m.marks)
    if ('Ending' in k) {
      const label = k.Ending.passes.join(', ')
      endings.set(k.Ending.start, '<ending type="start" number="' + label + '"/>')
      stops.set(k.Ending.end, '<ending type="stop" number="' + label + '"/>')
    }
  const groups = m.staff_groups.map((g, j) => {
    const ids = m.parts.map((p) => p.staves.map((s) => s.id))
    const first = ids.findIndex((row) => row.includes(g.staves[0])),
      last = ids.findIndex((row) => row.includes(g.staves.at(-1)!))
    if (
      first < 0 ||
      ids
        .slice(first, last + 1)
        .flat()
        .join() !== g.staves.join()
    ) {
      w.warn('分组跨越部分谱表')
      return
    }
    if (first === last && g.brace) return
    return { first, last, n: j + 1, symbol: g.brace ? 'brace' : 'bracket' }
  })
  m.parts.forEach((p, i) => {
    for (const g of groups)
      if (g?.first === i)
        out.push(
          '<part-group type="start" number="' +
            g.n +
            '"><group-symbol>' +
            g.symbol +
            '</group-symbol></part-group>',
        )
    out.push('<score-part id="P' + (i + 1) + '"><part-name>' + esc(p.name) + '</part-name></score-part>')
    for (const g of [...groups].reverse())
      if (g?.last === i) out.push('<part-group type="stop" number="' + g.n + '"/>')
  })
  for (const span of w.spans)
    if (!['beam', 'cresc', 'dim'].includes(span.name)) w.warn('未导出范围记号 ' + span.name)
  const slurs = m.marks.flatMap(({ kind: k }) =>
    'Range' in k && ['slur', 'phrase'].includes(k.Range.name) ? [k.Range] : [],
  )
  out.push('</part-list>')
  m.parts.forEach((p, part) => {
    out.push('<part id="P' + (part + 1) + '">')
    const active = new Map<number, number>()
    function arcTags(e: Event) {
      let arcs = ''
      for (const [index, num] of active)
        if (slurs[index].end === e.id) {
          arcs += '<slur type="stop" number="' + num + '"/>'
          active.delete(index)
        }
      slurs.forEach((span, index) => {
        if (span.start === e.id) {
          let num = 1
          while ([...active.values()].includes(num)) num++
          active.set(index, num)
          arcs +=
            '<slur type="start" number="' + num + '"' + (span.name === 'phrase' ? ' placement="above"' : '') + '/>'
        }
      })
      return arcs
    }
    let mt = m.meter
    m.measures.forEach((bar, i) => {
      r.location = { measure: i + 1, part: String(part + 1) }
      if (bar.meter) mt = bar.meter
      out.push(
        '<measure number="' + esc(bar.number ?? String(i + 1)) + '"' + (bar.pickup ? ' implicit="yes"' : '') + '>',
        boundary(m.boundaries[i].line, true, endings.get(m.boundaries[i].id) ?? ''),
      )
      const flow = m.boundaries[i].flow
      if (flow === 'Page' || flow === 'Line')
        out.push('<print new-' + (flow === 'Page' ? 'page' : 'system') + '="yes"/>')
      if (!i || bar.key || bar.meter) {
        out.push('<attributes>')
        if (!i) out.push('<divisions>' + 384 * scale + '</divisions>')
        const k = i ? bar.key : m.key
        if (k)
          out.push(
            '<key><fifths>' +
              fifths(k) +
              '</fifths><mode>' +
              (k.endsWith('m') ? 'minor' : 'major') +
              '</mode></key>',
          )
        if (!i || bar.meter) out.push(timeXML(mt))
        if (!i) {
          if (p.staves.length > 1) out.push('<staves>' + p.staves.length + '</staves>')
          p.staves.forEach((s, j) => {
            const clef = clefs[s.clef]
            check(clef, '谱号无效')
            out.push(
              '<clef number="' +
                (j + 1) +
                '"><sign>' +
                clef.slice(0, -1) +
                '</sign><line>' +
                clef.slice(-1) +
                '</line></clef>',
            )
          })
        }
        out.push('</attributes>')
      }
      if (!part && !i && w.tempo)
        out.push('<direction><direction-type>' + tempoTag(w.tempoUnit, w.tempo) + '</direction-type></direction>')
      let cursor = 0
      p.voices.forEach((v, vi) => {
        const seq = bar.voices[v.id]
        if (!seq) return
        if (cursor) out.push('<backup><duration>' + cursor + '</duration></backup>')
        cursor = 0
        for (const { voice, time, args } of w.fixedText.get(bar.id) ?? []) {
          if (voice !== v.id) continue
          const offset = (time.num * 1536 * scale) / time.den
          if (!Number.isInteger(offset)) w.warn('固定文字拍位按 MusicXML 时间精度取近似值')
          const staff = p.staves.length > 1 ? p.staves.findIndex((s) => s.id === v.staff) + 1 : 0
          out.push(directionXML('<words>' + esc(args[0]) + '</words>', vi + 1, staff, args[1], Math.round(offset)))
        }
        let beaming = false
        for (const { Event: e, triplet, bracket, outer } of events(seq, true)) {
          const depth = outer ? 2 : triplet ? 1 : 0
          let tags = ''
          if (triplet === 1) {
            if (outer?.triplet === 1) tags += tupletStart(1, outer.bracket)
            tags += tupletStart(depth, bracket)
          } else if (triplet === 3) {
            tags += `<tuplet type="stop" number="${depth}"/>`
            if (outer?.triplet === 3) tags += '<tuplet type="stop" number="1"/>'
          }
          const n =
            scale *
            (e.duration
              ? (lengthOf(e.duration) * 1536 * 2 ** depth) / 3 ** depth
              : typeof mt === 'object'
                ? (1536 * mt.fixed.groups.reduce((a, b) => a + b, 0)) / mt.fixed.unit
                : 0)
          check(n > 0 && Number.isSafeInteger(n), '整小节休止需要固定拍号')
          const staff = p.staves.findIndex((s) => s.id === (e.staff ?? v.staff)) + 1
          supported(staff, '不支持跨分部移谱')
          const dir = (body: string, placement?: string) =>
            out.push(directionXML(body, vi + 1, p.staves.length > 1 ? staff : 0, placement))
          for (const point of w.points.get(e.id) ?? []) {
            if (point.name === 'toClef') {
              const clef = Object.entries(clefs).find(([name]) => name.toLowerCase() === point.args[0])?.[1]
              supported(clef, '不支持该谱号')
              out.push(`<attributes><clef number="${staff}"><sign>${clef.slice(0, -1)}</sign><line>${clef.slice(-1)}</line></clef></attributes>`)
              continue
            }
            const body = directionBody(point)
            if (body) dir(body, point.name === 'text' ? point.args[1] : undefined)
          }
          let beam = beaming ? 'continue' : '',
            stop = ''
          for (const span of w.spans) {
            if (span.name === 'beam') {
              if (span.start === e.id) {
                beam = 'begin'
                beaming = true
              }
              if (span.end === e.id) {
                beam = 'end'
                beaming = false
              }
            } else if (span.name === 'cresc' || span.name === 'dim') {
              if (span.start === e.id)
                dir('<wedge type="' + (span.name === 'cresc' ? 'crescendo' : 'diminuendo') + '"/>')
              if (span.end === e.id) stop = '<wedge type="stop"/>'
            }
          }
          const st = p.staves.length > 1 ? staff : 0
          for (const g of e.before) out.push(eventXML(w, g, 0, vi + 1, st, 0, '', arcTags(g), '<grace/>'))
          out.push(eventXML(w, e, n, vi + 1, st, depth, beam, arcTags(e), '', tags))
          for (const g of e.after)
            out.push(eventXML(w, g, 0, vi + 1, st, 0, '', arcTags(g), '<grace steal-time-previous="0"/>'))
          if (stop) dir(stop)
          cursor += n
        }
      })
      out.push(boundary(m.boundaries[i + 1].line, false, stops.get(m.boundaries[i + 1].id) ?? ''), '</measure>')
    })
    out.push('</part>')
  })
  out.push('</score-partwise>')
  return out.filter(Boolean).join('\n')
}
