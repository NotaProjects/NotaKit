import { supported, check, type Report } from '../core/diagnostics.js'
import { notes, type Event } from '../core/model.js'
import { keys, fifths, alter, meter, lengthOf, duration } from '../core/theory.js'
import { Builder } from '../core/builder.js'
import { decode } from '../shared/decode.js'
import { Track } from '../shared/text.js'
import { abcFont } from './fonts.js'
import { ABCPage } from './pages.js'
import { navigation, signs } from './symbols.js'

function ratio(s: string) {
  const m = /^(\d*)(\/*)(\d*)$/.exec(s)
  check(m, '无效的 ABC 时值 ' + s)
  const value = Number(m[1] || 1) / (m[3] ? +m[3] : 2 ** m[2].length)
  check(Number.isFinite(value) && value > 0, 'ABC 时值须为正数')
  return value
}
function key(s: string, r: Report) {
  if (s === 'Hp' || s === 'HP') {
    r.warn('高地风笛调号以 D 大调保留 F♯、C♯ 和 G 本位音，未保留专用调号外观')
    return 'D'
  }
  const token =
    /^([A-G][b#]?)\s*(minor|min|m\b|major|maj|dor\w*|mix\w*|lyd\w*|phr\w*|loc\w*|aeo\w*|ion\w*)?/i.exec(s)
  supported(token, '不支持 ABC 调号 ' + s)
  const tonic = token[1],
    mode = token[2]?.slice(0, 3).toLowerCase()
  if (/^(m|min|aeo)$/.test(mode ?? '')) {
    fifths(tonic + 'm')
    return tonic + 'm'
  }
  const offset = ({ dor: -2, mix: -1, lyd: 1, phr: -4, loc: -5 } as Record<string, number>)[mode ?? '']
  if (offset) {
    const k = keys[0][fifths(tonic) + 7 + offset]
    supported(k, '调号超出范围')
    r.warn('调式 ' + s + ' 使用同调号 ' + k + ' 记谱，保留实际音高')
    return k
  }
  if (s.slice(token[0].length).trim() && !s.includes('clef=')) r.warn('未识别调号附加参数 ' + s)
  fifths(tonic)
  return tonic
}

function tone(t: Track, k: string, s: string, tied?: Event) {
  const match = /^([_=^]*)([a-gA-G])([',]*)$/.exec(s)
  check(match, '无效的 ABC 音高 ' + s)
  const [, a, letter, oct] = match
  const step = letter.toUpperCase(),
    octave = (step === letter ? 4 : 5) + oct.split("'").length - oct.split(',').length
  if (a) t.accidentals.set(step, a === '=' ? 0 : a.length * (a[0] === '^' ? 1 : -1))
  // 续音继承被延长音的变音，不把前一小节的变音带给后续音符。
  const source =
    !a && tied ? notes(tied).find((n) => n.pitch.step === step && n.pitch.octave === octave) : undefined
  return t.b.note({ step, octave, alter: source?.pitch.alter ?? t.accidentals.get(step) ?? alter(k, step) })
}
function chordParts(base: string, b: Builder) {
  const body = base.slice(1, -1)
  const tones: string[] = []
  let scale = 1, pos = 0
  for (const m of body.matchAll(/((?:\^{1,2}|_{1,2}|=)?[a-gA-G][',]*)([\d/]*)/gy)) {
    b.checkAdditionalNotes(tones.length + 1)
    const length = ratio(m[2])
    if (!tones.length) scale = length
    supported(length === scale, '不支持各音时值不同的 ABC 和弦')
    tones.push(m[1])
    pos += m[0].length
  }
  supported(tones.length && pos === body.length, '不支持该 ABC 和弦 ' + base.slice(0, 25))
  return { tones, scale }
}

export function read(input: string | Uint8Array, r: Report) {
  const b = new Builder(),
    m = b.music,
    tracks = new Map<string, Track>()
  const grace = new Map<Track, Event[]>()
  function keyAt(t: Track) {
    for (let i = t.i; i > 0; i--) {
      const k = m.measures[i]?.key
      if (k) return k
    }
    return m.key
  }
  const endings = new Map<Track, { start: number; passes: number[] }>()
  function closeEnding(t: Track) {
    const entry = endings.get(t)
    if (!entry) return
    const end = m.boundaries[t.i + Number(t.active)].id
    check(end !== entry.start, '反复房号没有小节')
    if (!m.marks.some(({ kind: k }) => 'Ending' in k && k.Ending.start === entry.start && k.Ending.end === end))
      b.mark({ Ending: { ...entry, end } })
    endings.delete(t)
  }
  const barSlots: number[] = []
  let partOrder = '',
    inBody = false
  const sections: { label: string; measure: number }[] = []
  function jump(name: string, measure: number) {
    const end = m.measures[measure]?.id
    check(end, '跳转记号缺少小节')
    if (
      !m.marks.some(
        ({ kind: k }) =>
          'Navigation' in k &&
          k.Navigation.name === name &&
          'End' in k.Navigation.anchor &&
          k.Navigation.anchor.End === end,
      )
    )
      b.mark({ Navigation: { name, anchor: { End: end } } })
  }
  let current = '',
    unit = 0,
    tunes = 0,
    verse = 0,
    slots: Event[] = [],
    seen = false
  function track() {
    let t = tracks.get(current)
    if (!t) {
      const p = b.part()
      t = new Track(b, b.voice(p, b.staff(p).id, current))
      tracks.set(current, t)
    }
    return t
  }
  function field(tag: string, value: string) {
    const s = value.trim()
    switch (tag) {
      case 'X':
        check(++tunes === 1 && !seen, '一次只能导入一首 ABC 乐曲')
        break
      case 'T':
        if (!b.score.title) b.score.title = s
        else b.score.subtitle = [b.score.subtitle, s].filter(Boolean).join('\n')
        break
      case 'C':
        b.score.composer = s
        break
      case 'V':
        current = s.split(/\s/)[0]
        if (/\b(bass|alto|tenor)\b/i.test(s)) {
          const t = track(),
            p = m.parts.find((p) => p.voices.includes(t.voice))!
          p.staves[0].clef = /bass/i.test(s) ? 'Bass' : /alto/i.test(s) ? 'Alto' : 'Tenor'
        }
        break
      case 'Q': {
        const q = /^(?:"([^"]+)"\s*)?(?:(\d+\/\d+)\s*=\s*)?(\d+)(?:\s*"([^"]+)")?$/.exec(s)
        if (!q) {
          b.expression = s.replaceAll('"', '')
          break
        }
        const d = duration(ratio(q[2] ?? '1/4'))
        const beat = d.unit + '.'.repeat(d.dots)
        if (!seen) {
          b.tempo = q[3]
          b.tempoUnit = beat
          b.expression = q[1] || q[4] || ''
        } else track().pendingPoints.push({ name: 'tempo', args: [q[3], 'unit=' + beat] })
        break
      }
      case 'I':
        if (!/^linebreak\s+[$!]$/.test(s)) r.warn('未导入 ABC 字段 I')
        break
      case 'P':
        if (!inBody) partOrder = s.replace(/\s+/g, '')
        else {
          const t = track()
          sections.push({ label: s, measure: t.i })
          t.pendingPoints.push({ name: 'text', args: [s] })
        }
        break
      case 'L':
        unit = ratio(s)
        break
      case 'K':
      case 'M': {
        const t = seen ? track() : undefined
        supported(!t?.active, '暂不支持小节中间改变调拍')
        const target = t?.i ? b.bar(t.i) : m
        if (tag === 'K') {
          inBody = true
          target.key = key(s, r)
          if (/\b(bass|alto|tenor)\b/i.test(s)) field('V', (current || '1') + ' ' + s)
        } else target.meter = meter(s === 'C' ? '4/4' : s === 'C|' ? '2/2' : s)
        break
      }
      case 'w': {
        verse++
        let i = 0,
          barIndex = 0,
          previous: ReturnType<Builder['lyric']> | undefined
        for (const token of s.match(/(?:\\.|[^\s\-|_*])+|[_*|]/g) ?? []) {
          if (token === '|') {
            while (barIndex < barSlots.length && (!barSlots[barIndex] || barSlots[barIndex] < i)) barIndex++
            i = barSlots[barIndex++] ?? slots.length
            continue
          }
          if (token !== '_' && token !== '*') {
            check(slots[i], 'ABC 歌词超出本行音符数')
            previous = b.lyric(slots[i], verse, token.replaceAll('~', ' ').replace(/\\(.)/g, '$1'))
          }
          if (token === '_' && previous && slots[i]) previous.end = slots[i].id
          i++
        }
        break
      }
      case 'Z':
      case 'O':
      case 'R':
      case 'N':
      case 'S':
      case 'H':
        b.score.credit = [b.score.credit, tag + ':' + s].filter(Boolean).join('\n')
        break
      default:
        r.warn('未导入 ABC 字段 ' + tag)
    }
  }
  const page = new ABCPage()
  let line = 0
  for (const raw of decode(input)
    .replace(/\\\r?\n/g, '')
    .split(/\r?\n/)) {
    r.location = { line: ++line }
    if (page.read(raw, r)) continue
    const directive = /^\s*(?:%%|I:\s*)(\w+font\s+.+)/.exec(raw)
    if (directive && abcFont(b.score, directive[1].replace(/%.*/, ''), r)) continue
    let s = raw.replace(/%.*/, '').trim()
    if (!s) continue
    if (!seen && /^\d+\/\d+\s*=\s*\d+$/.test(s)) {
      r.warn('未标明 Q: 的速度行按曲首速度读取')
      field('Q', s)
      continue
    }
    if (/^[A-Za-z]:/.test(s)) {
      field(s[0], s.slice(2))
      continue
    }
    if (!unit) {
      const mt = m.meter
      unit =
        typeof mt === 'object' && mt.fixed.groups.reduce((a, b) => a + b, 0) / mt.fixed.unit < 0.75
          ? 1 / 16
          : 1 / 8
    }
    verse = 0
    barSlots.length = 0
    slots = []
    let factor = 1
    while (s) {
      if (s[0] === '`') {
        r.warn('未保留反引号标记的音符间距')
        s = s.slice(1).trimStart()
        continue
      }
      const inline = /^\[([VKMLQP]):([^\]]+)\]/.exec(s)
      if (inline) {
        field(inline[1], inline[2])
        s = s.slice(inline[0].length).trimStart()
        continue
      }
      const t = track()
      r.location.measure = t.i + 1
      r.location.voice = current || '1'
      const house = /^\[?(\d+(?:,\d+)*)(?![\d/-])/.exec(s)
      if (house && (!t.active || s.startsWith('['))) {
        if (t.active) {
          // 房号可在小节内部开始。用隐藏小节线隔开公共段和不同遍次。
          t.bar('[|]', 'abc', true)
          r.warn('小节中的房号起点已用隐藏小节线分隔')
        }
        if (!t.i) b.bar(0)
        closeEnding(t)
        const passes = house[1].split(',').map(Number)
        check(
          passes.every((n) => n > 0 && n <= 65535),
          '房号超出范围',
        )
        endings.set(t, { start: m.boundaries[t.i].id, passes })
        s = s.slice(house[0].length).trimStart()
        continue
      }
      const ornament = /^\{(\/?)([^}]+)\}/.exec(s)
      if (ornament) {
        const parts = ornament[2].match(/(?:\^{1,2}|_{1,2}|=)?[a-gA-G][',]*/g)
        supported(parts && parts.join('') === ornament[2], '不支持该倚音组')
        const k = keyAt(t)
        const group = parts.map((p) => b.grace(tone(t, k, p)))
        // ({ab}c) 从第一个倚音起弧，{ab}(cd) 从主音起弧。
        while (t.opens > 0) {
          t.arcs.push(group[0])
          t.opens--
        }
        grace.set(t, [...(grace.get(t) ?? []), ...group])
        if (ornament[1]) r.warn('保留倚音，未保留倚音斜杠')
        s = s.slice(ornament[0].length).trimStart()
        continue
      }
      if (s[0] === '$' || (s[0] === '!' && !s.includes('!', 1) && !t.active && t.i > 0)) {
        if (t.i > 0 && !t.active) m.boundaries[t.i].flow = 'Line'
        else r.warn('小节内的强制换行无法保留')
        s = s.slice(1).trimStart()
        continue
      }
      check(!/^(?:(?:\^{1,2}|_{1,2}|=)[zxZ]|[zxZ][',])/.test(s), 'ABC 休止符不能带升降号或八度记号')
      const token =
        /^(?:\[\||:\|:|:\||\|:|::|\|\]|\|\||\||"[^"]*"|![^!]*!|[().HLMPTuv-]|[<>]+|\[[^\]]+\][\d/]*|(?:\^{1,2}|_{1,2}|=)?[a-gA-G][',]*[\d/]*|[zxZ][\d/]*)/.exec(
          s,
        )?.[0]
      check(token, '无法解析 ABC 片段 ' + s.slice(0, 25))
      s = s.slice(token.length).trimStart()
      if ((token.includes('|') && /^[|:[\]]+$/.test(token)) || token === '::') {
        barSlots.push(slots.length)
        t.bar(token, 'abc')
        if (token.startsWith(':') || token === '|]' || token === '||') closeEnding(t)
        continue
      }
      if (token === '(' && s.startsWith('3')) {
        t.triplet()
        s = s.slice(1).trimStart()
        continue
      }
      if (token === '(') {
        supported(!/^\d/.test(s), '暂不支持 ABC 连音组')
        t.opens++
        continue
      }
      if (token === ')') {
        t.close(false)
        continue
      }
      if (token === '-') {
        check(t.last && !t.tie, '延音线缺少起点')
        t.tie = true
        continue
      }
      if (/^[!".HLMPTuv]/.test(token)) {
        const sign = token.startsWith('!') ? token.slice(1, -1) : token
        if (token.startsWith('"')) {
          const text = token.slice(1, -1)
          t.pendingPoints.push({
            name: /^[\^_]/.test(text) ? 'text' : 'chord',
            args: text.startsWith('_') ? [text.slice(1), 'below'] : [text.replace(/^\^/, '')],
          })
        } else if (Object.hasOwn(navigation, sign)) {
          jump(navigation[sign], t.i - Number(!t.active))
        } else if (Object.hasOwn(signs, sign)) t.pendingPoints.push({ name: signs[sign], args: [] })
        else r.warn('未识别 ABC 装饰记号 ' + token)
        continue
      }
      if (/^[<>]/.test(token)) {
        const prev = t.last
        check(prev?.duration && t.active && token.length <= 2, '断奏节奏标记位置错误')
        const short = 2 ** -token.length
        factor = token[0] === '>' ? short : 2 - short
        prev.duration = duration(lengthOf(prev.duration) * (2 - factor))
        continue
      }
      seen = true
      const base = token.replace(/[\d/]+$/, ''),
        suffix = token.slice(base.length)
      const { tones, scale } = base.startsWith('[') ? chordParts(base, b) : { tones: [base], scale: 1 }
      const length = unit * ratio(suffix) * factor * scale
      factor = 1
      if (base === 'Z') {
        supported(!suffix, '暂不支持多小节休止')
        t.add('BarRest')
        continue
      }
      // 普通音符最长为二附点全音符。超出后按全音符和剩余时值拆分。
      supported(length <= 128, 'ABC 单音时值不能超过 128 个全音符')
      const whole = length > 1.75 ? Math.ceil(length) - 1 : 0
      const last = duration(length - whole)
      if (whole) {
        supported(!t.remaining, '不支持连音组内的超长时值')
        r.warn('长时值拆分记谱，有音高的事件用延音线连接')
      }
      const rest = base === 'z' || base === 'x'
      check(!rest || !grace.has(t), '倚音需要有音高的主音')
      if (!rest) b.checkAdditionalNotes(tones.length * (whole + 1))
      const k = keyAt(t)
      const chord = rest ? [] : tones.map((p) => tone(t, k, p, t.tie ? t.last : undefined))
      for (let i = 0; i <= whole; i++) {
        const d = i === whole ? last : { unit: 1, dots: 0 }
        if (rest) t.add(base === 'z' ? 'Rest' : 'Skip', d)
        else if (i === 0) {
          const main = t.add({ Chord: chord }, d)
          main.before = grace.get(t) ?? []
          grace.delete(t)
          slots.push(main)
        } else {
          t.tie = true
          t.add({ Chord: chord.map((n) => b.note({ ...n.pitch })) }, d)
        }
      }
    }
    check(factor === 1, '节奏标记缺少后一个音符')
  }
  check(!grace.size, '倚音缺少主音')
  for (const t of tracks.values()) {
    closeEnding(t)
    t.finish()
  }
  if (partOrder) {
    const [a, bPart] = sections
    const labels = sections.map((s) => s.label).join('')
    if (sections.length === 2 && a.measure === 0 && bPart.measure > 0 && partOrder === labels + a.label) {
      jump('fine', bPart.measure - 1)
      jump('dcAlFine', m.measures.length - 1)
    } else if (partOrder !== labels) r.warn('未还原 ABC 演奏顺序 ' + partOrder)
  }
  page.apply(b.score, r)
  return b.finish()
}
