import { convert, check, type Report } from '../core/diagnostics.js'
import { events, type NotaScore, type Event, type Voice } from '../core/model.js'
import { meter } from '../core/theory.js'
import { Builder } from '../core/builder.js'
import { decode } from '../shared/decode.js'
import { Track } from '../shared/text.js'
import { jpFont, applyJPDefault } from './fonts.js'
import { readJPPage } from './pages.js'
import { normalizeKey, melody, words } from './reader.js'
import { writeNumbered } from './writer.js'

function header(b: Builder, s: string, r: Report) {
  const field = /^(\w+)\s*=\s*(.*)$/.exec(s)
  check(field, '无法解析 JP-Word 谱头')
  const tag = field[1],
    value = field[2].replace(/^\{([^{}]*)\}$/, '$1')
  if (!value) return
  const score = b.score
  if (tag === 'Expression') {
    const speed = /^(?:♩|J(_*))\s*=\s*(\d+)\}?(?:\s+(.+))?$/.exec(value.replace(/^\{/, ''))
    if (speed) {
      b.tempoUnit = String(4 * 2 ** (speed[1]?.length ?? 0))
      b.tempo = speed[2]
    }
    b.expression = speed ? (speed[3] ?? '') : value
  } else if (tag === 'Tempo') b.tempo = value
  else if (tag === 'Title') score.title = value
  else if (tag === 'SubTitle' || tag === 'SubTitle2') score.subtitle = [score.subtitle, value].filter(Boolean).join('\n')
  else if (tag === 'Composer') score.composer = value
  else if (tag === 'Arranger') score.arranger = value
  else if (tag === 'Lyricist') score.lyricist = value
  else if (tag === 'KeyAndMeters') {
    const [key, mt, ...rest] = value.split(',')
    b.music.key = normalizeKey(key)
    if (mt) b.music.meter = meter(mt.trim())
    if (rest.length) r.warn('只读取第一组拍号')
  } else if (['WordsByAndMusicBy', 'TitleMetaLeft', 'TitleMetaRight', 'Intro', 'Instrument'].includes(tag)) {
    if (tag !== 'WordsByAndMusicBy') r.warn('谱头附加文字已并入署名区')
    const credit = tag === 'WordsByAndMusicBy' ? field[2].replace(/^\{(.*)\}$/, '$1') : value
    score.credit = [score.credit, credit.replaceAll('\\n', '\n')].filter(Boolean).join('\n')
  } else r.warn('未导入谱头字段 ' + tag)
}

function readJPWABC(input: string | Uint8Array, r: Report) {
  const b = new Builder()
  b.score.view = 'Jianpu'
  let defaultFont: ReturnType<typeof jpFont>
  const tracks = new Map<string, Track>()
  // @小节,音序 以文件顺序跨谱表编号。记录每个实际写入的小节，续行不重复计数。
  const bars: { voice: Voice; index: number }[] = []
  function barEvents({ voice, index }: (typeof bars)[number]): Event[] {
    return [...events(b.music.measures[index].voices[voice.id])].map((n) => n.Event)
  }
  let section = '',
    grouped = false
  const rows = decode(input).split(/\r\n?|\n/)
  let line = 0
  while (line < rows.length) {
    let s = rows[line].trim()
    r.location = { line: ++line }
    if (s.startsWith('.')) {
      check(!grouped, '声部分组未结束')
      section = s.slice(1).trim()
      continue
    }
    if (!s || (section !== 'Words' && s.startsWith('//'))) continue
    if (section === 'Title') header(b, s, r)
    else if (section === 'Options') readJPPage(b.score, s, r)
    else if (section === 'Fonts') defaultFont = jpFont(b.score, s, r) ?? defaultFont
    else if (section === 'Voice' || section.startsWith('Voice.')) {
      s = s.replace(/\/\/.*/, '').trim()
      if (/^\{\/?Voices\}$/i.test(s)) {
        check(grouped === s.startsWith('{/'), '声部分组起止不匹配')
        grouped = !grouped
        continue
      }
      let label = section.slice(6)
      if (grouped) {
        const part = /^\[([^\]]+)\]\s*/.exec(s)
        check(part, '分组曲行缺少声部名称')
        label = part[1].trim()
        s = s.slice(part[0].length)
      }
      let track = tracks.get(label)
      if (!track) {
        const part = b.music.parts[0] ?? b.part()
        const staff = b.staff(part, label === 'LH' ? 'Bass' : 'Treble')
        staff.name = label
        track = new Track(b, b.voice(part, staff.id))
        tracks.set(label, track)
      }
      const start = track.i + Number(track.active)
      if (label) r.location.voice = label
      melody(track, s, r, true)
      for (let i = start; i < track.i + Number(track.active); i++) bars.push({ voice: track.voice, index: i })
    } else if (section === 'Words') {
      // 连续斜线是歌词占位，不能按注释剥离。
      while (line < rows.length && !/^\s*(?:\.|W\d)/.test(rows[line])) s += ' ' + rows[line++].trim()
      const word = /^W(\d+)(?:\([^)]*\))?(?:@(\d+),(\d+))?(?:\([^)]*\))?:(.*)$/.exec(s)
      check(word && bars.length, '无法解析 JP-Word 歌词段或缺少 .Voice')
      const start = Number(word[2] ?? 1) - 1,
        offset = Number(word[3] ?? 1) - 1
      check(bars[start] && offset >= 0, 'JP-Word 歌词起点超出曲谱')
      const slots = bars
        .slice(start)
        .flatMap(barEvents)
        .filter((e) => e.kind !== 'Rest')
      words(b, slots.slice(offset), +word[1], word[4], true, r)
    } else if (section === 'Attachments') {
      const text = /^Text@(\d+),(\d+)(\([^)]*\))?\s*=\s*AttachText\d+,\s*(.+?)(?:,\s*\{[\d.,\s-]+\})?$/.exec(s)
      if (!text) {
        r.warn('未识别 JP-Word 附件')
        continue
      }
      const bar = bars[+text[1] - 1],
        event = bar && barEvents(bar)[+text[2] - 1]
      check(event, 'JP-Word 文字附件超出曲谱')
      b.point(bar.voice, event, 'text', [text[4]])
      if (text[3]) r.warn('文字已对位到原音符，未保留自定义坐标')
    } else if (section) r.warn('未导入 .' + section + ' 段')
    else throw Error('JP-Word 文件缺少段头')
  }
  check(!grouped, '声部分组未结束')
  for (const [label, track] of tracks) {
    r.location = { voice: label }
    if (track.pendingPoints.length) r.warn('奏法缺少目标音符')
    track.finish()
  }
  if (tracks.size > 1)
    b.music.staff_groups.push({
      id: b.next++,
      brace: true,
      staves: [...tracks.values()].map((t) => t.voice.staff),
    })
  const last = b.music.boundaries.at(-1)
  if (last) last.flow = 'Auto'
  applyJPDefault(b.score, defaultFont)
  return b.finish()
}

export const importJPWABC = (input: string | Uint8Array) => convert('jpwabc', (r) => readJPWABC(input, r))
export const exportJPWABC = (score: NotaScore) => convert('jpwabc', (r) => writeNumbered(score, r, true))
export function encodeJPWABC(text: string) {
  const bytes = new Uint8Array(2 + text.length * 2),
    view = new DataView(bytes.buffer)
  view.setUint16(0, 0xfeff, true)
  for (let i = 0; i < text.length; i++) view.setUint16(2 + i * 2, text.charCodeAt(i), true)
  return bytes
}
