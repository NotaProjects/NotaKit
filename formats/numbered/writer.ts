import { supported, type Report } from '../core/diagnostics.js'
import {
  events as sequence,
  notes,
  type NotaScore,
  type Pitch,
  type Event,
  type Voice,
  type Bar,
} from '../core/model.js'
import { steps, keys, fifths, alter, meterText, lengthOf } from '../core/theory.js'
import { Writer } from '../core/writer.js'
import { barText, wrap, lyricLines, textHeader } from '../shared/text.js'
import { jpFonts } from './fonts.js'
import { jpPage } from './pages.js'
import { tonic, fanMarks, jpMarks } from './symbols.js'

function degree(k: string, p: Pitch, jp: boolean) {
  const n = steps.indexOf(p.step) - tonic(k) + (p.octave - 4) * 7
  const diff = p.alter - alter(k, p.step)
  supported(Math.abs(diff) <= 1, '无法保留重升降音')
  const sign = diff === 0 ? '' : p.alter === 0 ? (jp ? '#b' : '=') : diff === 1 ? '#' : jp ? 'b' : '$'
  const shift = Math.floor(n / 7),
    digit = String(1 + (((n % 7) + 7) % 7))
  return (jp ? sign + digit : digit + sign) + (shift < 0 ? ',' : "'").repeat(Math.abs(shift))
}

export function writeNumbered(score: NotaScore, r: Report, jp: boolean) {
  const w = new Writer(score, r),
    m = w.m,
    fmt = jp ? 'jpwabc' : 'fanqie'
  const allVoices = m.parts.flatMap((p) => p.voices)
  // Q 行对应谱表。没有独立歌词的第二声部写回同一行的临时声部。
  const primary = new Map<number, Voice>()
  const layers = new Map<number, Voice>()
  const voices = allVoices.filter((v) => {
    const main = primary.get(v.staff)
    if (!main) {
      primary.set(v.staff, v)
      return true
    }
    supported(!jp, 'JP-Word 暂不支持同一谱表内多个声部')
    const inline =
      !layers.has(main.id) &&
      m.measures.every(({ voices }) => {
        const seq = voices[v.id]
        return (
          !seq?.length ||
          (voices[main.id]?.length && [...sequence(seq)].every(({ Event: e }) => !w.lyrics.has(e.id)))
        )
      })
    if (!inline) {
      w.warn('同谱表附加声部无法写为临时声部，已拆成独立谱表')
      return true
    }
    layers.set(main.id, v)
    return false
  })
  const major = (key: string) => {
    if (key.endsWith('m')) w.warn('使用关系大调标注简谱，保留实际音高')
    return keys[0][fifths(key) + 7]
  }
  const title = textHeader(score.title),
    credits = [
      score.lyricist && score.lyricist + ' 词',
      score.composer && score.composer + ' 曲',
      score.arranger && score.arranger + ' 编曲',
      score.credit,
    ]
      .filter(Boolean)
      .join('\n')
  if (typeof m.meter === 'string') w.warn('缺少固定拍号，简谱使用 4/4')
  const mt = typeof m.meter === 'string' ? '4/4' : meterText(m.meter)
  const lines: string[] = []
  const beat = w.tempoUnit
  let speed = w.tempo
  const jpBeat = jp && /^(8|16|32|64|128)$/.test(beat) ? 'J' + '_'.repeat(Math.log2(Number(beat) / 4)) : ''
  if (speed && beat !== '4' && !jpBeat) {
    const quarter = Number(speed) * 4 * lengthOf({ unit: parseInt(beat), dots: beat.split('.').length - 1 })
    speed = String(Math.max(1, Math.round(quarter)))
    w.warn('简谱速度折算为四分音符每分钟 ' + speed + ' 拍')
  }
  const staves = m.parts.flatMap((p) => p.staves)
  const labels = voices.map((v, i) => staves.find((st) => st.id === v.staff)?.name || '声部' + (i + 1))
  const hands = jp && labels.join() === 'RH,LH'
  const grouped = jp && !hands && voices.length > 1
  const jpWords: string[] = [],
    attachments: string[] = []
  let writtenBars = 0
  if (jp) {
    if (grouped) {
      supported(
        new Set(labels).size === labels.length && labels.every((label) => !/[\r\n\[\]]/.test(label)),
        'JP-Word 声部名称重复或含保留字符',
      )
    }
    if (voices.length > 1) {
      supported(
        m.measures.every((bar) => voices.every((v) => bar.voices[v.id]?.length)),
        'JP-Word 暂不支持中途增减声部',
      )
      if (
        m.staff_groups.length !== 1 ||
        !m.staff_groups[0].brace ||
        m.staff_groups[0].staves.join() !== voices.map((v) => v.staff).join()
      )
        w.warn('JP-Word 将多谱表合并为一组大括号')
    }
    lines.push(
      '// ************** JPW-ABC File Ver 1.0 (for JP-Word v5.50m) **************',
      ...jpPage(score.print, r),
      ...jpFonts(score.print.fonts, r),
      '.Title',
      'Title = {' + title + '}',
    )
    const [subtitle, ...extra] = score.subtitle?.split(/\r?\n/) ?? []
    if (extra.length > 1) r.warn('JP-Word 最多两个副标题，其余行已合并')
    for (const [tag, value] of [
      ['SubTitle', subtitle],
      ['SubTitle2', extra.join(' ')],
      ['Composer', score.composer],
      ['Lyricist', score.lyricist],
      ['Arranger', score.arranger],
    ])
      if (value) lines.push(tag + ' = {' + textHeader(value) + '}')
    lines.push('KeyAndMeters = {1=' + major(m.key) + ',' + mt + '}')
    if (score.credit) lines.push('WordsByAndMusicBy = {' + score.credit.replace(/\r\n?|\n/g, '\\n') + '}')
    if (speed || w.expression)
      lines.push(
        'Expression = ' +
          [speed && '{' + (jpBeat || '♩') + '=' + speed + '}', textHeader(w.expression)].filter(Boolean).join(' '),
      )
    lines.push('')
    if (!hands) lines.push('.Voice')
  } else {
    lines.push('V:1.0')
    if (title) lines.push('B:' + title)
    if (score.subtitle) lines.push('B:' + textHeader(score.subtitle))
    if (credits) lines.push(...credits.split('\n').map((c) => 'Z:' + c))
    lines.push('D:' + major(m.key), 'P:' + mt)
    if (speed || w.expression) lines.push('J:' + [speed, w.expression].filter(Boolean).join(' '))
  }
  const group =
    !jp &&
    m.staff_groups.find(
      (g) => !g.brace && g.staves.join() === m.parts.flatMap((p) => p.staves.map((st) => st.id)).join(),
    )
  let placeBracket = !!group && voices.length === primary.size
  if (!jp && m.staff_groups.length > Number(placeBracket)) w.warn('未保留局部谱表分组')
  function writeBar(bar: Bar, voice: Voice, k: string, tokens: string[], slots?: Event[]) {
    let eventIndex = 0
    const seq = bar.voices[voice.id]
    supported(seq?.length, '简谱暂不支持空声部小节')
    let previous: Event | undefined
    for (const { Event: e, triplet } of sequence(seq)) {
      eventIndex++
      if (!jp && previous && w.points.get(e.id)?.some((p) => p.name === 'breakBeam')) tokens.push('^')
      previous = e
      const ns = notes(e)
      supported(jp || ns.length <= 1, '番茄简谱无法保留和弦内音')
      supported(e.duration && e.kind !== 'Skip' && !(jp && e.hidden), '简谱无法保留占位或整小节事件')
      if (ns.length || e.kind === 'Rhythm' || (!jp && e.kind === 'Rest')) slots?.push(e)
      const digits = ns.map((n) => degree(k, n.pitch, jp)).join('')
      const head =
        ns.length > 1
          ? '[' + digits + ']'
          : digits || (e.kind === 'Rhythm' ? (jp ? 'x' : '9') : e.hidden ? '8' : '0')
      const d = e.duration,
        beats = lengthOf(d) * 4
      supported(d.unit >= 4 || Number.isInteger(beats), '简谱无法保留此时值')
      const tail =
        d.unit >= 4 ? (jp ? '_' : '/').repeat(Math.log2(d.unit / 4)) + '.'.repeat(d.dots) : '-'.repeat(beats - 1)
      let prefix = '',
        suffix = slots && placeBracket ? '&sbf' : ''
      if (slots) placeBracket = false
      for (const point of w.points.get(e.id) ?? []) {
        const table = jp ? jpMarks : fanMarks
        const key = Object.keys(table).find((k) => table[k] === point.name)
        if (key) {
          if (jp) prefix += '{' + key + '}'
          else suffix += '&' + key
        } else if (jp && point.name === 'tempo' && point.args.length === 1) {
          prefix += '{J=' + point.args[0] + '}'
        } else if (jp && point.name === 'text') {
          attachments.push(
            'Text@' +
              writtenBars +
              ',' +
              eventIndex +
              ' = AttachText1, ' +
              textHeader(point.args[0]) +
              ',{1.0,1.0}',
          )
        } else if (!jp && ['text', 'chord'].includes(point.name))
          suffix += '"' + (point.name === 'chord' ? 'hx:' : '') + point.args[0] + '"'
        else if (point.name !== 'breakBeam') w.warn('未导出简谱记号 ' + point.name)
      }
      for (const span of w.spans) {
        const pair = (
          { beam: ['~', ''], bracket: ['&zkh', '&ykh'], cresc: ['<', '!'], dim: ['>', '!'] } as Record<
            string,
            string[]
          >
        )[span.name]
        if (jp || !pair) {
          w.warn('未导出范围 ' + span.name)
          continue
        }
        if (span.start === e.id) suffix += pair[0]
        if (span.end === e.id) suffix += pair[1]
      }
      tokens.push(
        prefix +
          (jp ? e.before.map((a) => '{' + degree(k, notes(a)[0].pitch, true) + '}').join('') : '') +
          (triplet === 1 ? (jp ? '{(3}' : '(y') : '') +
          wrap(
            w,
            e,
            head +
              tail +
              (jp ? '' : e.before.map((a) => '[' + degree(k, notes(a)[0].pitch, false) + ']').join('')) +
              e.after.map((a) => '[h' + degree(k, notes(a)[0].pitch, false) + ']').join('') +
              suffix,
            fmt,
          ) +
          (triplet === 3 ? ')' : ''),
      )
    }
  }
  // 参与声部变化时另起一组曲行，空缺的小节不补有声事件。
  const cuts = [0]
  for (let i = 1; i < m.measures.length; i++)
    if (
      ((!jp || grouped) && m.boundaries[i].flow !== 'Auto') ||
      voices.some((v) => !!m.measures[i].voices[v.id] !== !!m.measures[i - 1].voices[v.id])
    )
      cuts.push(i)
  cuts.push(m.measures.length)
  for (let g = 0; g < cuts.length - 1; g++) {
    const start = cuts[g]
    if (!jp && m.boundaries[start].flow === 'Page') lines.push('[fenye]')
    if (grouped) lines.push('{Voices}')
    voices.forEach((v, vi) => {
      if (!m.measures[start].voices[v.id]) return
      const firstBar = writtenBars + 1
      if (hands) lines.push('.Voice.' + labels[vi])
      const slots: Event[] = [],
        tokens = [start ? '' : barText(w, 0, fmt)]
      let k = m.key
      m.measures.forEach((bar, i) => {
        if (i < start || i >= cuts[g + 1]) {
          if (i < start && bar.key) k = bar.key
          return
        }
        r.location = { measure: i + 1, voice: String(vi + 1) }
        if (bar.key) {
          k = bar.key
          k = major(k)
          tokens.push((jp ? '"1=' : '"k:') + k + '"')
        }
        if (bar.meter) tokens.push(jp ? meterText(bar.meter) : '"p:' + meterText(bar.meter) + '"')
        const pass = w.endings.get(m.boundaries[i].id)
        if (pass && vi === 0) tokens.push('["' + pass + '."')
        const layer = layers.get(v.id)
        if (layer && bar.voices[layer.id]?.length) {
          tokens.push('{dsb')
          writeBar(bar, layer, k, tokens)
          tokens.push('}')
        }
        if (jp) writtenBars++
        writeBar(bar, v, k, tokens, slots)
        tokens.push(barText(w, i + 1, fmt))
        if (jp && m.boundaries[i + 1].flow !== 'Auto')
          tokens.push(m.boundaries[i + 1].flow === 'Page' ? '$(true,0,0,true)' : '$(true)')
        if (vi === 0 && w.endingStops.has(m.boundaries[i + 1].id)) tokens.push(']')
      })
      const prefix = grouped ? '[' + labels[vi] + '] ' : jp ? '' : 'Q' + (voices.length === 1 ? '' : vi + 1) + ':'
      lines.push(prefix + tokens.join(' ').trim())
      const lyrics = lyricLines(w, slots, fmt, firstBar)
      if (jp) jpWords.push(...lyrics)
      else lines.push(...lyrics)
    })
    if (grouped) lines.push('{/Voices}')
  }
  if (jp) {
    lines.push('', '.Words', ...jpWords)
    if (attachments.length) lines.push('', '.Attachments', ...attachments)
    lines.push('', '.Layout')
  }
  return lines.join(jp ? '\r\n' : '\n')
}
