import { supported, check, type Report } from '../core/diagnostics.js'
import { notes, type Note, type Event, type Voice, type Fraction, type Lyric } from '../core/model.js'
import { dynamics, keys, fifths, meter, duration } from '../core/theory.js'
import { Builder } from '../core/builder.js'
import { readXMLPage } from './pages.js'
import { clefs, styles, types, heads, symbols } from './symbols.js'
import { positive, ticksPerWhole, ticks, textTime } from './timing.js'
import { readXMLFonts } from './fonts.js'
import { parseXML, type Element } from './xml.js'

function skip(b: Builder, i: number, v: Voice, gap: number) {
  supported(gap % 9 === 0, '暂不支持三连音内部的时间空隙')
  gap /= 9
  while (gap > 0) {
    const size = Math.min(512, 2 ** Math.floor(Math.log2(gap)))
    b.event(i, v, 'Skip', duration(size / 512))
    gap -= size
  }
}
function attributes(node: Element, b: Builder, i: number, r: Report) {
  const target = i ? b.bar(i) : b.music
  supported(!node.get('transpose'), '暂不支持移调乐器')
  for (const k of node.all('key')) {
    const mode = k.value('mode') || 'major'
    supported(k.value('fifths') && ['major', 'minor'].includes(mode), '不支持该 MusicXML 调式')
    const key = keys[+(mode === 'minor')][+k.value('fifths') + 7]
    check(key, '调号超出范围')
    if (b.music.parts.length > 1) {
      const shared = target.key ?? b.music.key
      supported(fifths(shared) === fifths(key), '不支持分部独立调号')
      if (shared !== key) r.warn('分部调号相同但调式不一致，沿用第一分部调式并保留实际音高')
      continue
    }
    target.key = key
  }
  for (const t of node.all('time')) {
    supported(t.all('beats').length <= 1, '暂不支持多组异分母拍号')
    const mt = t.get('senza-misura') ? 'free' : meter(t.value('beats') + '/' + t.value('beat-type'))
    if (b.music.parts.length > 1)
      supported(JSON.stringify(mt) === JSON.stringify(target.meter), '不支持分部独立拍号')
    target.meter = mt
  }
  for (const c of node.children)
    if (
      !(
        c.name === 'staff-details' &&
        !c.children.length &&
        Object.keys(c.attrs).every((k) => k === 'print-object' && c.attrs[k] === 'yes')
      ) &&
      !['divisions', 'time', 'key', 'clef', 'staves'].includes(c.name)
    )
      r.warn('未导入谱表属性 ' + c.name)
}
function barline(
  node: Element,
  b: Builder,
  i: number,
  r: Report,
  open: Map<string, { start: number; passes: number[] }>,
) {
  const at = i + (node.attrs.location === 'left' ? 0 : 1)
  const repeat = node.get('repeat'),
    style = node.value('bar-style')
  const ending = node.get('ending')
  if (ending) {
    const id = b.music.boundaries[at].id
    const passes = ending.attrs.number?.split(',').map(Number)
    if (ending.attrs.type === 'start') {
      check(passes?.length && passes.every((x) => Number.isInteger(x) && x > 0 && x <= 65535), '反复房号无效')
      open.set('ending', { start: id, passes })
    } else {
      const first = open.get('ending')
      if (first && first.start !== id) {
        if (
          !b.music.marks.some(
            ({ kind: k }) => 'Ending' in k && k.Ending.start === first.start && k.Ending.end === id,
          )
        )
          b.mark({ Ending: { ...first, end: id } })
        open.delete('ending')
      } else r.warn('反复房号缺少起点')
    }
  }
  if (repeat) {
    const start = repeat.attrs.direction === 'forward'
    const end = start ? undefined : positive(Number(repeat.attrs.times ?? 2))
    check(!end || end <= 65535, '反复次数过大')
    b.line(at, { Repeat: { start, end } })
  } else if (style) {
    if (Object.hasOwn(styles, style)) b.line(at, styles[style])
    else r.warn('未保留小节线 ' + style)
  }
}

function noteMarks(
  b: Builder,
  v: Voice,
  e: Event,
  note: Note | undefined,
  node: Element,
  r: Report,
  slurs: Map<string, Event>,
) {
  for (const slur of node.all('notations').flatMap((n) => n.all('slur'))) {
    const key = v.id + ':' + (slur.attrs.number ?? '1')
    if (slur.attrs.type === 'start') slurs.set(key, e)
    if (slur.attrs.type === 'stop') {
      const start = slurs.get(key)
      check(start, '圆滑线缺少起点')
      b.span('slur', start, e)
      slurs.delete(key)
    }
  }
  const a = node.get('accidental'),
    head = node.value('notehead')
  if (note && a)
    note.accidental = a.attrs.cautionary === 'yes' || a.attrs.parentheses === 'yes' ? 'Courtesy' : 'Force'
  if (note && head) {
    if (Object.hasOwn(heads, head)) note.head = heads[head]
    else r.warn('未识别符头 ' + head)
  }
  for (const n of node.all('notations').flatMap((x) => x.children)) {
    if (n.name === 'fermata') b.point(v, e, n.attrs.type === 'inverted' ? 'fermataBelow' : 'fermata')
    else if (n.name === 'arpeggiate') b.point(v, e, 'arpeggio')
    else if (Object.hasOwn(symbols, n.name)) {
      for (const child of n.children) {
        if (child.name === 'fingering' && note) b.mark({ Finger: { note: note.id, text: child.text } })
        else if (Object.hasOwn(symbols[n.name], child.name)) b.point(v, e, symbols[n.name][child.name])
        else r.warn('未识别记号 ' + child.name)
      }
    } else if (!['tied', 'slur', 'tuplet'].includes(n.name)) r.warn('未识别记号 ' + n.name)
  }
}

function textArgs(text: string, placement?: string) {
  return placement === 'below' || placement === 'above' ? [text, placement] : [text]
}

export function readXML(input: string | Uint8Array, r: Report) {
  const root = parseXML(input, r)
  supported(root.name === 'score-partwise', '仅支持 score-partwise MusicXML')
  const b = new Builder(),
    m = b.music
  b.score.title = root.get('work')?.value('work-title') || root.value('movement-title') || undefined
  if (root.value('movement-title') && root.value('movement-title') !== b.score.title)
    b.score.subtitle = root.value('movement-title')
  for (const c of root.get('identification')?.all('creator') ?? []) {
    const role = c.attrs.type
    if (role === 'composer' || role === 'lyricist' || role === 'arranger') b.score[role] = c.text
    else b.score.credit = [b.score.credit, c.text].filter(Boolean).join('\n')
  }
  readXMLPage(root, b.score, r)
  readXMLFonts(root, b.score, r)
  const names = new Map(
    root
      .get('part-list')
      ?.all('score-part')
      .map((x) => [x.attrs.id, x.value('part-name')]),
  )
  const byPart = new Map<string, number[]>()
  for (const src of root.all('part')) {
    const p = b.part(names.get(src.attrs.id)),
      voices = new Map<string, Voice>()
    const pending = new Map<string, number>(),
      slurs = new Map<string, Event>()
    const open = new Map<string, { start: number; passes: number[] }>()
    const graceNotes = new Map<number, Event[]>()
    const extensions = new Map<string, Lyric>()
    const wedges = new Map<string, { name: string; start: Event; voice: number; end: Event }>()
    const directions: { item: Element; voice?: string; staff?: string; placement?: string }[] = []
    let divisions = 1
    const bars = src.all('measure')
    check(bars.length && (m.parts.length === 1 || bars.length === m.measures.length), '各分部小节数量不一致或为空')
    for (const [i, measure] of bars.entries()) {
      const bar = b.bar(i)
      if (measure.attrs.number !== String(i + 1)) bar.number = measure.attrs.number
      bar.pickup = measure.attrs.implicit === 'yes'
      let cursor = 0,
        previous: Event | undefined,
        previousVoice = '',
        previousTicks = 0
      const fixedText: { voice: string; staff: string; args: string[]; time: Fraction }[] = []
      const beams = new Map<number, Event>()
      const triples = new Map<number, { count: number; bracket?: boolean; number?: string }[]>()
      const clefChanges = new Map<number, { name: string; at: number }>()
      const ends = new Map<number, number>()
      for (const node of measure.children) {
        r.location = { part: src.attrs.id, measure: i + 1, line: node.line }
        if (node.name === 'attributes') {
          if (node.get('divisions')) divisions = positive(+node.value('divisions'))
          supported(!cursor || !['time', 'key'].some((n) => node.get(n)), '暂不支持小节中间改变调拍')
          attributes(node, b, i, r)
          const count = positive(+(node.value('staves') || p.staves.length || 1))
          check(count <= 64, '谱表过多')
          while (p.staves.length < count) b.staff(p)
          for (const c of node.all('clef')) {
            const st = p.staves[Number(c.attrs.number ?? 1) - 1]
            const sign = c.value('sign')
            const clef = Object.keys(clefs).find(
              (k) => clefs[k] === sign + (c.value('line') || (sign === 'F' ? '4' : '2')),
            )
            supported(st && clef, '不支持该谱号')
            if (c.get('clef-octave-change')) r.warn('八度谱号改为普通谱号，保留实际音高，谱面音区会变化')
            if (!i && !cursor) st.clef = clef
            else clefChanges.set(st.id, { name: clef.toLowerCase(), at: cursor })
          }
          continue
        }
        if (node.name === 'print') {
          if (i && node.attrs['new-page'] === 'yes') m.boundaries[i].flow = 'Page'
          else if (i && node.attrs['new-system'] === 'yes' && m.boundaries[i].flow === 'Auto')
            m.boundaries[i].flow = 'Line'
          continue
        }
        if (node.name === 'sound' || node.name === 'direction') {
          const items = node.all('direction-type').flatMap((x) => x.children)
          const sound = node.name === 'sound' ? node : node.get('sound')
          if (sound?.attrs.tempo && !items.some((x) => x.name === 'metronome')) items.push(sound)
          for (const item of items) {
            const voice = node.value('voice'),
              staff = node.value('staff'),
              placement = node.attrs.placement
            if (item.name === 'words' && node.get('offset')) {
              fixedText.push({
                voice,
                staff,
                args: textArgs(item.text, placement),
                time: textTime(cursor, node.value('offset'), divisions),
              })
            } else if (item.name === 'wedge' && item.attrs.type === 'stop') {
              const key = item.attrs.number ?? '1',
                open = wedges.get(key)
              const end = open?.end
              if (open && end && end !== open.start) b.span(open.name, open.start, end)
              else r.warn('渐变记号缺少端点')
              wedges.delete(key)
            } else directions.push({ item, voice, staff, placement })
          }
          continue
        }
        if (node.name === 'barline') {
          barline(node, b, i, r, open)
          continue
        }
        if (node.name === 'backup' || node.name === 'forward') {
          const n = ticks(node, divisions)
          cursor += node.name === 'backup' ? -n : n
          check(cursor >= 0 && cursor <= 65536 * 3, '声部时间超出小节范围')
          previous = undefined
          if (node.name === 'backup') continue
        } else if (node.name !== 'note') {
          if (node.name !== 'print') r.warn('未导入 MusicXML 元素 ' + node.name)
          continue
        }
        if (node.name === 'forward' && !node.value('voice') && voices.size > 1) continue
        if (!p.staves.length) b.staff(p)
        const id = node.value('voice') || '1',
          st = p.staves[Number(node.value('staff') || 1) - 1]
        r.location.voice = id
        check(st, '谱表编号无效')
        let v = voices.get(id)
        if (!v) {
          v = b.voice(p, st.id, id === '1' ? '' : id)
          voices.set(id, v)
        }
        const end = ends.get(v.id) ?? 0
        if (node.name === 'forward') {
          if (node.value('voice') || (voices.size === 1 && end === cursor - ticks(node, divisions))) {
            check(cursor >= end, '时间空隙与声部重叠')
            skip(b, i, v, cursor - end)
            ends.set(v.id, cursor)
          }
          continue
        }
        const grace = node.get('grace')
        const ratio = node.get('time-modification')
        const actual = ratio ? +ratio.value('actual-notes') : 1
        const normal = ratio ? +ratio.value('normal-notes') : 1
        const depth = !ratio ? 0 : actual === 3 && normal === 2 ? 1 : actual === 9 && normal === 4 ? 2 : -1
        supported(depth >= 0, '暂不支持该连音比例')
        const chord = !!node.get('chord'),
          len = grace ? 0 : ticks(node, divisions)
        const pitch = node.get('pitch'),
          rest = node.get('rest')
        if (pitch) check(pitch.value('octave') && pitch.value('step'), '缺少音高信息')
        const note = pitch
          ? b.note({ step: pitch.value('step'), octave: +pitch.value('octave'), alter: +pitch.value('alter') })
          : undefined
        check(note || rest || node.get('unpitched'), '音符缺少音高或休止')
        if (grace) {
          supported(note && !chord && !ratio, '暂不支持倚音和弦或倚音连音组')
          const index = types.indexOf(node.value('type') || 'eighth')
          supported(index >= 0, '未知倚音时值')
          const g = b.grace(note, { unit: 2 ** index, dots: node.all('dot').length })
          noteMarks(b, v, g, note, node, r, slurs)
          if (grace.attrs['steal-time-previous'] !== undefined && previous && previousVoice === id)
            previous.after.push(g)
          else graceNotes.set(v.id, [...(graceNotes.get(v.id) ?? []), g])
          continue
        }
        let e: Event
        if (chord) {
          supported(
            note &&
              previous &&
              id === previousVoice &&
              len === previousTicks &&
              notes(previous).length &&
              previous.staff === (st.id === v.staff ? undefined : st.id),
            '不支持异时值或跨谱表和弦',
          )
          e = previous
          notes(e).push(note)
        } else {
          check(cursor >= end, '同一声部的音符重叠')
          skip(b, i, v, cursor - end)
          const whole = rest?.attrs.measure === 'yes'
          if (!note && !rest) r.warn('无固定音高的音符转为节奏音符')
          e = b.event(
            i,
            v,
            note ? { Chord: [note] } : rest ? (whole ? 'BarRest' : 'Rest') : 'Rhythm',
            whole ? undefined : duration((len * actual) / (ticksPerWhole * normal)),
          )
          if (graceNotes.has(v.id)) {
            check(note, '倚音需要有音高的主音')
            e.before = graceNotes.get(v.id)!
            graceNotes.delete(v.id)
          }
          if (node.attrs['print-object'] === 'no') {
            supported(rest, '暂不支持隐藏有音高的音符')
            e.hidden = true
          }
          if (st.id !== v.staff) e.staff = st.id
          previous = e
          previousVoice = id
          previousTicks = len
          const clef = clefChanges.get(st.id)
          if (clef) {
            supported(cursor === clef.at, '换谱号的拍位没有对应音符')
            b.mark({ Point: { scope: { Staff: st.id }, anchor: { Before: e.id }, name: 'toClef', args: [clef.name] } })
            clefChanges.delete(st.id)
          }
          // time-modification 表示累积比例。内层闭合后只给外层计一个成员。
          const stack = triples.get(v.id) ?? []
          const tags = node.all('notations').flatMap(n => n.all('tuplet'))
          for (const tag of tags.filter(t => t.attrs.type === 'start')) {
            const { bracket, number } = tag.attrs
            if (bracket && !['yes', 'no'].includes(bracket)) r.warn('无法识别连音组括号设置')
            stack.push({ count: 0, number, bracket: bracket === 'yes' ? true : bracket === 'no' ? false : undefined })
          }
          if (!stack.length && depth === 1) stack.push({ count: 0 })
          check(stack.length === depth, '三连音未结束或嵌套比例与起止标记不一致')
          const stops = tags.filter(t => t.attrs.type === 'stop')
          while (stack.length) {
            const group = stack[stack.length - 1]
            group.count++
            if (group.count < 3) break
            stack.pop()
            const stop = stops.shift()
            check(!stop || (stop.attrs.number ?? '1') === (group.number ?? '1'), '三连音结束编号不一致')
            b.triplet(i, v, group.bracket)
          }
          check(!stops.length, '三连音提前结束')
          triples.set(v.id, stack)
          cursor += len
          ends.set(v.id, cursor)
        }
        for (const target of directions.splice(0)) {
          const { item, voice, staff } = target
          if ((voice && voice !== id) || (staff && Number(staff) !== Number(node.value('staff') || 1))) {
            directions.push(target)
            continue
          }
          if (item.name === 'words') b.point(v, e, 'text', textArgs(item.text, target.placement))
          else if (item.name === 'dynamics') {
            for (const d of item.children)
              if (dynamics.includes(d.name)) b.point(v, e, d.name)
              else r.warn('未识别力度 ' + d.name)
          } else if (item.name === 'sound' || item.name === 'metronome') {
            const speed = item.attrs.tempo ?? item.value('per-minute')
            const beat = item.name === 'sound' ? 4 : 2 ** types.indexOf(item.value('beat-unit'))
            const unit = beat + '.'.repeat(item.all('beat-unit-dot').length)
            if (Number.isInteger(+speed) && +speed > 0 && +speed <= 65535 && beat >= 1)
              b.point(v, e, 'tempo', unit === '4' ? [speed] : [speed, 'unit=' + unit])
            else b.point(v, e, 'text', [speed])
          } else if (item.name === 'wedge' && ['crescendo', 'diminuendo'].includes(item.attrs.type)) {
            wedges.set(item.attrs.number ?? '1', {
              name: item.attrs.type === 'crescendo' ? 'cresc' : 'dim',
              start: e,
              end: e,
              voice: v.id,
            })
          } else r.warn('未识别指示 ' + item.name)
        }
        for (const wedge of wedges.values()) if (wedge.voice === v.id) wedge.end = e
        const beam = node
          .all('beam')
          .find((x) => (x.attrs.number ?? '1') === '1')
          ?.text.trim()
        if (beam === 'begin') beams.set(v.id, e)
        if (beam === 'end') {
          const first = beams.get(v.id)
          if (
            first &&
            (notes(first).length || first.kind === 'Rhythm') &&
            (notes(e).length || e.kind === 'Rhythm') &&
            first !== e
          )
            b.span('beam', first, e)
          else r.warn('无法表示的连杠端点')
          beams.delete(v.id)
        }
        for (const lyric of node.all('lyric')) {
          const verse = Number(lyric.attrs.number ?? 1),
            key = v.id + ':' + verse
          const text = lyric
            .all('text')
            .map((x) => x.text)
            .join('')
          const ext = lyric.get('extend')
          if (text && !rest) {
            const target = b.lyric(e, verse, text)
            const position = lyric.value('syllabic')
            if (['single', 'begin', 'middle', 'end'].includes(position)) target.position = position
            else if (position) r.warn('无法识别歌词词内位置')
            if (ext) extensions.set(key, target)
            else extensions.delete(key)
          } else if (ext) {
            const target = extensions.get(key)
            if (target && target.start !== e.id) target.end = e.id
            else r.warn('歌词延长缺少起点')
            if (ext.attrs.type === 'stop') extensions.delete(key)
          }
        }
        const notation = node.get('notations')
        noteMarks(b, v, e, note, node, r, slurs)
        if (note) {
          const key = id + ':' + JSON.stringify(note.pitch)
          const ties = node.all('tie').length ? node.all('tie') : (notation?.all('tied') ?? [])
          for (const tie of ties) {
            if (tie.attrs.type === 'stop') {
              const from = pending.get(key)
              check(from, '延音线缺少起点')
              b.mark({ Tie: { from, to: note.id } })
              pending.delete(key)
            }
            if (tie.attrs.type === 'start') pending.set(key, note.id)
          }
        }
      }
      if (!p.staves.length) b.staff(p)
      check(![...triples.values()].some(stack => stack.length), '三连音未结束')
      supported(!clefChanges.size, '换谱号后缺少同谱表音符')
      if (!voices.size) voices.set('1', b.voice(p, p.staves[0].id))
      if (![...voices.values()].some((v) => bar.voices[v.id])) bar.voices[p.voices[0].id] = []
      for (const { voice, staff, args, time } of fixedText) {
        const candidates = p.voices.filter((v) => bar.voices[v.id])
        const preferred = voices.get(voice)
        const v =
          (preferred && candidates.includes(preferred) ? preferred : undefined) ??
          candidates.find((v) => v.staff === p.staves[Number(staff || 1) - 1]?.id) ??
          candidates[0]
        if ((voice && v !== preferred) || (!voice && staff && v.staff !== p.staves[Number(staff) - 1]?.id))
          r.warn('固定文字的指定声部不存在，使用本小节可用声部')
        b.mark({ Point: { scope: { Voice: v.id }, anchor: { Fixed: [bar.id, time] }, name: 'text', args } })
      }
    }
    if (open.size) r.warn('反复房号缺少终点')
    check(!graceNotes.size, '倚音缺少主音')
    check(!pending.size && !slurs.size, '连线未结束')
    byPart.set(
      src.attrs.id,
      p.staves.map((st) => st.id),
    )
    if (directions.length || wedges.size) r.warn('分部末尾指示缺少锚点')
    if (p.staves.length > 1) m.staff_groups.push({ id: b.next++, brace: true, staves: p.staves.map((s) => s.id) })
  }
  const stacks = new Map<string, { brace: boolean; staves: number[] }>()
  for (const n of root.get('part-list')?.children ?? []) {
    const key = n.attrs.number ?? '1'
    if (n.name === 'score-part') for (const g of stacks.values()) g.staves.push(...(byPart.get(n.attrs.id) ?? []))
    if (n.name !== 'part-group') continue
    if (n.attrs.type === 'start') stacks.set(key, { brace: n.value('group-symbol') === 'brace', staves: [] })
    else {
      const g = stacks.get(key)
      if (g && g.staves.length > 1) m.staff_groups.push({ ...g, id: b.next++ })
      stacks.delete(key)
    }
  }
  return b.finish()
}
