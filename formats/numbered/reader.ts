import { supported, check, type Report } from '../core/diagnostics.js'
import { notes, type Pitch, type Event } from '../core/model.js'
import { steps, fifths, alter, meter, lengthOf, duration } from '../core/theory.js'
import { Builder } from '../core/builder.js'
import { Track } from '../shared/text.js'
import { tonic, fanMarks, jpMarks } from './symbols.js'

export function normalizeKey(s: string) {
  const key = s
    .trim()
    .replace(/^[16]\s*=\s*/, '')
    .replace(/[♭$]/g, 'b')
    .replace('♯', '#')
    .replace(/^([b#])([A-G])$/, '$2$1')
  fifths(key)
  return key
}

function pitch(k: string, s: string): Pitch {
  const n = tonic(k) + Number(s.match(/[1-7]/)?.[0]) - 1
  const step = steps[(n + 7) % 7],
    octave = 4 + Math.floor(n / 7) + s.split("'").length - s.split(',').length
  const a = alter(k, step)
  return {
    step,
    octave,
    alter: s.includes('=') || s.includes('#b') ? 0 : a + (s.includes('#') ? 1 : /[b$]/.test(s) ? -1 : 0),
  }
}
function jpDigits(token: string) {
  return token.replaceAll('g', "'").replaceAll('d', ',').replaceAll('n', '=')
}

function fanSigns(t: Track, token: string, r: Report) {
  const b = t.b,
    e = t.last
  if (token.startsWith('$')) {
    const boundary = b.music.boundaries[t.i]
    if (boundary && !t.active)
      boundary.flow = token.slice(2, -1).split(',')[3]?.trim().toLowerCase() === 'true' ? 'Page' : 'Line'
    else r.warn('小节内换行无法保留')
    return
  }
  if (token.startsWith('{') && !token.startsWith('{C:')) {
    for (const key of token.slice(1, -1).split(',')) {
      if (Object.hasOwn(jpMarks, key)) t.pendingPoints.push({ name: jpMarks[key], args: [] })
      else r.warn('未识别 JP-Word 奏法 ' + key)
    }
    return
  }
  if (!e) {
    r.warn('记号缺少锚点 ' + token)
    return
  }
  const key = token.slice(1)
  if (token[0] === '"') {
    const text = token.slice(1, -1)
    b.point(t.voice, e, text.startsWith('hx:') ? 'chord' : 'text', [text.replace(/^hx:/, '')])
  } else if (key === 'zkh') t.bracket = e
  else if (key === 'ykh' && t.bracket) {
    b.span('bracket', t.bracket, e)
    t.bracket = undefined
  } else if (key === 'sbf') {
    t.staffBracket = true
  } else if (Object.hasOwn(fanMarks, key)) b.point(t.voice, e, fanMarks[key])
  else r.warn('未识别的简谱记号 ' + token)
}
export function melody(t: Track, s: string, r: Report, jp: boolean) {
  let k = t.b.music.key
  for (const bar of t.b.music.measures.slice(0, t.i + 1)) if (bar.key) k = bar.key
  let group = false
  const graceBefore: Event[] = []
  while (s) {
    s = s.trimStart()
    if (!s) break
    r.location.measure = t.i + 1
    const bar =
      !jp && s.startsWith('|]')
        ? '|'
        : /^(?:\[\|\]|:\|:|:\|\||\|\|:|\|\|\/|\|\||\|\]|\|[/*:]|:\||::|\|)/.exec(s)?.[0]
    if (bar) {
      t.bar(bar, jp ? 'jpwabc' : 'fanqie')
      s = s.slice(bar.length)
      continue
    }
    if (jp && s.startsWith('{')) {
      const tempo = /^\{J=(\d+)\}/.exec(s)
      if (tempo) {
        check(+tempo[1] > 0 && +tempo[1] <= 65535, '无效速度')
        t.pendingPoints.push({ name: 'tempo', args: [tempo[1]] })
        s = s.slice(tempo[0].length)
        continue
      }
      const before = /^\{((?:#b|[#bn])?[1-7][',gd]*)\}/.exec(s)
      if (before) {
        graceBefore.push(t.b.grace(t.b.note(pitch(k, jpDigits(before[1])))))
        s = s.slice(before[0].length)
        continue
      }
      s = s.replace(/^\{1=([^,}]+)(?:,(\d+\/\d+))?\}/, (_, key, time) => '"1=' + key + '" ' + (time || '') + ' ')
    }
    const change = /^(?:"(?:1=|k:)([^"]+)"|"p:(\d+\/\d+)"|(\d+\/\d+)(?=\s|$))/.exec(s)
    if (change && (jp || s.startsWith('"'))) {
      supported(!t.active, '暂不支持小节中间改变调拍')
      const target = t.i ? t.b.bar(t.i) : t.b.music
      if (change[1]) target.key = k = normalizeKey(change[1])
      else target.meter = meter(change[2] || change[3])
      s = s.slice(change[0].length)
      continue
    }
    const layer = !jp && /^\{\s*(?:dsb|bz)?\s*([^{}]+)\}/.exec(s)
    if (layer) {
      supported(!t.active && !t.auxiliary, '暂不支持小节中间或嵌套临时声部')
      const part = t.b.music.parts.find((p) => p.voices.includes(t.voice))!
      const aux = (t.extra ??= new Track(t.b, t.b.voice(part, t.voice.staff, 'extra')))
      check(aux.i + Number(aux.active) <= t.i, '临时声部小节重叠')
      aux.active = false
      aux.i = t.i
      aux.auxiliary = true
      melody(aux, layer[1].replace(/^\|\s*/, ''), r, false)
      s = s.slice(layer[0].length)
      continue
    }
    const grace = !jp && /^\[(h?)([1-7][',#$=]*)\]/.exec(s)
    if (grace) {
      check(t.last && notes(t.last).length, '后倚音缺少主音')
      const graceNotes = grace[1] ? t.last.after : t.last.before
      graceNotes.push(t.b.grace(t.b.note(pitch(k, grace[2]))))
      s = s.slice(grace[0].length)
      continue
    }
    if (!jp && /^\(\s*(?:-|:\|)/.test(s) && t.active && t.last) {
      t.arcs.push(t.last)
      s = s.slice(1)
      continue
    }
    // 右括号外的八度点同样修饰当前音，须在判断同音延音之前处理。
    if (!jp && t.last && /^\)+,+/.test(s)) s = s.replace(/^(\)+)(,+)/, '$2$1')
    if (!jp && t.last && s.startsWith(',')) {
      for (const n of notes(t.last)) {
        check(n.pitch.octave > 0, '音高越界')
        n.pitch.octave--
      }
      s = s.slice(1)
      continue
    }
    if (!jp && !t.active && /^\p{Script=Han}+$/u.test(s)) {
      r.warn('曲行末尾的中文说明未作为音符解析')
      break
    }
    if (!jp && s.startsWith(']')) {
      const end = t.b.music.boundaries[t.i]?.id
      check(t.ending && !t.active && end && end !== t.ending.start, '房号结束位置无效')
      t.b.mark({ Ending: { start: t.ending.start, end, passes: [t.ending.pass] } })
      t.ending = undefined
      s = s.slice(s.startsWith(']/') ? 2 : 1)
      continue
    }
    const house = !jp && /^\[\+*"(\d+)\.?"/.exec(s)
    if (house) {
      check(!t.active && !t.ending && +house[1] > 0 && +house[1] <= 65535, '房号起点无效')
      t.b.bar(t.i)
      t.ending = { start: t.b.music.boundaries[t.i].id, pass: +house[1] }
      s = s.slice(house[0].length)
      continue
    }
    if (!jp && s.startsWith('-') && !t.active && t.last && notes(t.last).length) {
      const chord = notes(t.last).map((n) => t.b.note(n.pitch))
      t.add({ Chord: chord }, { unit: 4, dots: 0 })
      t.slots.pop()
      s = s.slice(1)
      continue
    }
    if (!jp && /^[~^<>!]/.test(s)) {
      const op = s[0]
      if (op === '~' || op === '^') t.beam = op
      else if (!t.last) r.warn('渐变记号缺少起点')
      else if (op === '!') {
        if (t.wedge) t.b.span(t.wedge.name, t.wedge.start, t.last)
        else r.warn('渐变结束符没有起点')
        t.wedge = undefined
      } else t.wedge = { name: op === '<' ? 'cresc' : 'dim', start: t.last }
      s = s.slice(1).replace(/^\++/, '')
      continue
    }
    if (!jp && t.active && t.last?.duration && /^[-./]/.test(s)) {
      const d = t.last.duration
      t.last.duration = duration(
        s[0] === '-' ? lengthOf(d) + 1 / 4 : s[0] === '/' ? lengthOf(d) / 2 : lengthOf({ ...d, dots: d.dots + 1 }),
      )
      s = s.slice(1)
      continue
    }
    const decoration = (
      jp
        ? /^(?:\$(?:\([^)]*\))?|\{(?:C:|DunYin|BoYin|YanYin|Fermata|ZhongYin)[^}]*\}|"[^"]*")/
        : /^(?:&[a-zA-Z]+|"[^"]*")/
    ).exec(s)?.[0]
    if (decoration) {
      fanSigns(t, decoration, r)
      s = s.slice(decoration.length)
      continue
    }
    if (s.startsWith(jp ? '{(3}' : '(y')) {
      supported(!group, '暂不支持嵌套三连音')
      group = true
      t.triplet()
      s = s.slice(jp ? 4 : 2)
      continue
    }
    if (group && !t.remaining) {
      check(s.startsWith(')'), '三连音缺少右括号')
      group = false
      s = s.slice(1)
      continue
    }
    if (s[0] === '(' || s[0] === ')') {
      if (!jp && t.splitArc && /^\(\s*\|\//.test(s)) {
        t.arcs.push(t.splitArc)
        t.splitArc = undefined
      } else if (s[0] === '(') t.opens++
      else if (!jp && t.arcs[0] === t.last && !t.active) {
        t.splitArc = t.arcs.shift()
      } else if (!jp && !t.arcs.length) r.warn('忽略多余的连线右括号')
      else t.close(true, !jp)
      s = s.slice(1)
      continue
    }
    const drum = jp && /^X(\p{Script=Han}+)/u.exec(s)
    if (drum) {
      t.pendingPoints.push({ name: 'text', args: [drum[1]] })
      r.warn('打击乐名称已转为节奏符头上的文字')
      s = 'X' + s.slice(drum[0].length)
    }
    const token = (
      jp ? /^(?:\[(?:(?:#b|[#bn])?[1-7][',gd]*)+\]|(?:#b|[#bn])?[0-7xX][',gd]*)[_.]*/ : /^[0-9]['.,#$/=]*/
    ).exec(s)?.[0]
    check(token, '无法解析简谱片段 ' + s.slice(0, 22))
    s = s.slice(token.length)
    const ext = /^(?:\s*-)*/.exec(s)![0]
    s = s.slice(ext.length)
    const dots = token.split('.').length - 1,
      unit = 4 * 2 ** (token.split(jp ? '_' : '/').length - 1)
    check(dots <= 2 && unit <= 128, '附点或减时线过多')
    const d = duration(lengthOf({ unit, dots }) + (ext.split('-').length - 1) / 4)
    const left = t.active ? t.last : undefined
    if (/^[08]/.test(token)) {
      const rest = t.add('Rest', d)
      if (token[0] === '8') rest.hidden = true
      if (!jp) t.slots.push(rest)
    } else if (/^[9xX]/.test(token)) t.add('Rhythm', d)
    else {
      const normalized = jp ? jpDigits(token) : token
      const parts = normalized[0] === '[' ? normalized.match(/(?:#b|[#b=])?[1-7][',]*/g)! : [normalized]
      t.add({ Chord: parts.map((p) => t.b.note(pitch(k, p))) }, d)
    }
    if (graceBefore.length) {
      check(t.last && notes(t.last).length, '倚音缺少主音')
      t.last.before.push(...graceBefore.splice(0))
    }
    if (t.beam && t.last) {
      if (t.beam === '^') t.b.point(t.voice, t.last, 'breakBeam')
      else if (
        left &&
        left.duration &&
        left.duration.unit >= 8 &&
        d.unit >= 8 &&
        notes(left).length &&
        notes(t.last).length
      )
        t.b.span('beam', left, t.last)
      else r.warn('休止或长音不能作为手动连杠端点')
      t.beam = undefined
    }
  }
  check(!graceBefore.length, '倚音缺少主音')
  check(!group, '三连音未结束')
}
export function words(b: Builder, slots: Event[], verse: number, s: string, jp: boolean, r: Report) {
  let pos = 0
  const tokens = s.match(/\{[^}]+\}|[a-zA-Z]+|./gu) ?? []
  const syllables: (string | null)[] = []
  let lastText = -1
  for (let i = 0; i < tokens.length; i++) {
    let token = tokens[i]
    if (token === (jp ? '/' : '@')) {
      syllables.push(null)
      continue
    }
    if (/^[\s\-()|]$/.test(token) || (!jp && '/0^*'.includes(token))) continue
    // 延长占位后的标点仍属于前一个实字，不占下一个音。
    if (jp && lastText >= 0 && /^[，。！？、；,.!?:]$/.test(token)) {
      syllables[lastText] += token
      continue
    }
    if (token.startsWith('{')) token = token.slice(1, -1)
    while (i + 1 < tokens.length && /^[，。！？、；！,.!?:]$/.test(tokens[i + 1])) token += tokens[++i]
    if (!jp && token === '}') continue
    while (!jp && tokens[i + 1] === '~' && tokens[i + 2]) {
      token += tokens[i + 2]
      i += 2
    }
    lastText = syllables.length
    syllables.push(token)
  }
  // Dolce 逐槽配词。原稿空占位过多时，为后面的实字预留音符，避免截断句尾。
  const anchors = slots.filter((e) => e.kind !== 'Rest')
  let letters = syllables.filter(Boolean).length
  check(letters <= anchors.length, '歌词实字多于可对位音符，请检查并字或分段')
  // 番茄允许为休止显式留空，也有只为旋律音留空的稿件。
  let cursor = 0
  const cells = syllables.filter((text) => {
    while (slots[cursor]?.kind === 'Rest') {
      cursor++
      if (!text) return false
    }
    cursor++
    return true
  })
  for (const text of cells) {
    if (!text) {
      if (anchors.length - pos > letters) pos++
      else if (letters) r.warn('歌词空占位超出可用音符，已压缩空位以保留尾字')
      continue
    }
    b.lyric(anchors[pos++], verse, text)
    letters--
  }
}
export function readNumbered(input: string, r: Report) {
  const b = new Builder(),
    m = b.music
  b.score.view = 'Jianpu'
  const tracks = new Map<string, Track>()
  let t: Track | undefined,
    slots: Event[] = [],
    verse = 0,
    line = 0
  function track(id: string) {
    let v = tracks.get(id)
    if (!v) {
      const p = b.part()
      v = new Track(b, b.voice(p, b.staff(p).id, id === '1' ? '' : id))
      tracks.set(id, v)
    }
    return v
  }
  let groupStart = 0,
    previousVoice = 0
  const rows = input.split(/\r\n?|\n/)
  while (line < rows.length) {
    const s = rows[line].trim()
    r.location = { line: ++line }
    if (!s || s.startsWith('#')) continue
    if (s === '[fenye]') {
      if (m.boundaries.length) m.boundaries[m.boundaries.length - 1].flow = 'Page'
      continue
    }
    const f = /^([A-Z])(\d*)(?:"[^"]*"|<[^>]*>)?\s*[:：]\s*(.*)$/.exec(s)
    check(f, '无法识别番茄简谱行')
    const [, tag, id, value] = f
    switch (tag) {
      case 'V':
        break
      case 'J':
        if (/^\d+$/.test(value)) b.tempo = value
        else {
          const match = /^(\d+)\s+(.+)$/.exec(value)
          if (match) b.tempo = match[1]
          b.expression = match?.[2] ?? value
        }
        break
      case 'B':
        if (!b.score.title) b.score.title = value
        else b.score.subtitle = value
        break
      case 'Y':
      case 'S':
        b.score.credit = [b.score.credit, value].filter(Boolean).join('\n')
        break
      case 'Z':
        b.score.credit = [b.score.credit, value].filter(Boolean).join('\n')
        break
      case 'D':
        m.key = normalizeKey(value)
        break
      case 'P':
        m.meter = meter(value)
        break
      case 'Q': {
        const voice = Number(id || 1)
        if (voice <= previousVoice) {
          groupStart = m.measures.length
          const boundary = m.boundaries[groupStart]
          if (boundary?.flow === 'Auto' && !tracks.get(id || '1')?.active) boundary.flow = 'Line'
        }
        previousVoice = voice
        t = track(id || '1')
        if (!t.active && t.i < groupStart) t.i = groupStart
        const start = t.slots.length
        melody(t, value, r, false)
        slots = t.slots.slice(start)
        verse = 0
        break
      }
      case 'C':
        check(t, '歌词前缺少曲谱行')
        verse = id && +id > verse ? +id : verse + 1
        words(b, slots, verse, value, false, r)
        break
      default:
        r.warn('未导入番茄字段 ' + tag)
    }
  }
  for (const track of [...tracks.values()].flatMap((t) => (t.extra ? [t, t.extra] : [t]))) {
    check(!track.ending, '房号未结束')
    if (track.arcs.length || track.splitArc) {
      r.location = { voice: track.voice.name || '1' }
      r.warn('未保留缺少终点的跨行弧线')
      track.arcs.length = 0
    }
    if (track.wedge || track.bracket || track.pendingPoints.length) r.warn('未闭合的记号或缺少目标音符')
    track.finish()
  }
  if ([...tracks.values()].some((t) => t.staffBracket)) {
    const staves = m.parts.flatMap((p) => p.staves.map((s) => s.id))
    if (staves.length > 1) m.staff_groups.push({ id: b.next++, brace: false, staves })
    else r.warn('声部括号缺少第二谱表')
  }
  const last = m.boundaries.at(-1)
  if (last) last.flow = 'Auto'
  return b.finish()
}
