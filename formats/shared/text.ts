import { supported, check } from '../core/diagnostics.js'
import { notes, type Event, type Line, type Voice } from '../core/model.js'
import { Builder } from '../core/builder.js'
import type { Writer } from '../core/writer.js'

export type Dialect = 'abc' | 'fanqie' | 'jpwabc'
export class Track {
  i = 0
  active = false
  previous?: Event
  last?: Event
  tie = false
  arcs: Event[] = []
  ending?: { start: number; pass: number }
  wedge?: { name: string; start: Event }
  bracket?: Event
  beam?: string
  pendingPoints: { name: string; args: string[] }[] = []
  splitArc?: Event
  extra?: Track
  auxiliary = false
  remaining = 0
  triplet() {
    supported(!this.remaining, '不支持嵌套三连音')
    this.remaining = 3
  }
  opens = 0
  staffBracket = false
  slots: Event[] = []
  accidentals = new Map<string, number>()
  b: Builder
  voice: Voice
  constructor(b: Builder, voice: Voice) {
    this.b = b
    this.voice = voice
  }
  bar(token: string, fmt: Dialect, keepAccidentals = false) {
    check(!this.remaining, '三连音不能跨小节')
    if (this.active) {
      this.i++
      this.active = false
      if (!keepAccidentals) this.accidentals.clear()
    }
    if (!this.i) this.b.bar(0)
    let line: Line = 'Single'
    if (token.includes(':'))
      line = { Repeat: { start: token.endsWith(':'), end: token.startsWith(':') ? 2 : undefined } }
    else if (token === '|]' || (token === '||' && fmt === 'fanqie')) line = 'Final'
    else if (token === '||' || token === '||/') line = 'Double'
    else if (['[|]', '|/', '|*'].includes(token)) line = 'Hidden'
    this.b.line(this.i, line)
  }
  add(kind: Event['kind'], d?: Event['duration']) {
    const e = this.b.event(this.i, this.voice, kind, d)
    if (this.tie) {
      this.connect(this.last!, e, true)
      this.tie = false
    }
    while (this.opens > 0) {
      this.arcs.push(e)
      this.opens--
    }
    if (notes(e).length || e.kind === 'Rhythm') this.slots.push(e)
    if (this.remaining && !--this.remaining) this.b.triplet(this.i, this.voice)
    for (const p of this.pendingPoints) this.b.point(this.voice, e, p.name, p.args)
    this.pendingPoints = []
    this.previous = this.last
    this.last = e
    this.active = true
    return e
  }
  connect(a: Event, b: Event, tie: boolean) {
    if (!tie) {
      this.b.span('slur', a, b)
      return
    }
    check(a && b && a !== b && notes(a).length && notes(b).length, '延音线需要两个有音高的端点')
    const left = notes(a),
      right = notes(b)
    const byPitch = new Map<string, typeof right[number]>()
    for (const note of right) {
      const key = JSON.stringify(note.pitch)
      if (!byPitch.has(key)) byPitch.set(key, note)
    }
    const pairs = left.map((l) => byPitch.get(JSON.stringify(l.pitch)))
    check(pairs.every(Boolean), '延音线两端音高不同')
    pairs.forEach((n, i) => this.b.mark({ Tie: { from: left[i].id, to: n!.id } }))
  }
  close(numbered: boolean, fifo = false) {
    // 连续延音的中间音既开弧又闭弧，右括号只能关闭前一个音开启的弧线。
    const b = this.last
    let index = fifo ? 0 : this.arcs.length - 1
    while (!fifo && index >= 0 && this.arcs[index] === b) index--
    const a = index >= 0 ? this.arcs.splice(index, 1)[0] : undefined
    check(a && b, '缺少连线起点')
    this.connect(
      a,
      b,
      numbered &&
        notes(a).length === 1 &&
        JSON.stringify(notes(a)[0]?.pitch) === JSON.stringify(notes(b)[0]?.pitch) &&
        this.previous === a,
    )
  }
  finish() {
    check(!this.remaining, '三连音未结束')
    check(!this.tie && !this.arcs.length && !this.opens, '连线未结束')
  }
}
export function barText(w: Writer, i: number, fmt: Dialect) {
  const l = w.m.boundaries[i].line
  if (typeof l === 'object') {
    if (l.Repeat.end && l.Repeat.end !== 2) w.warn('反复次数简化为两次')
    return (l.Repeat.end ? ':' : '') + '|' + (l.Repeat.start ? ':' : '')
  }
  if (l === 'Omitted') return ''
  if (l === 'Final') return fmt === 'fanqie' ? '||' : '|]'
  if (l === 'Double') return fmt === 'fanqie' ? '||/' : '||'
  if (l === 'Hidden' && fmt !== 'abc') return fmt === 'fanqie' ? '|/' : '[|]'
  if (l !== 'Single') w.warn('特殊小节线转为普通线')
  return '|'
}
export function wrap(w: Writer, e: Event, s: string, fmt: Dialect) {
  if (e.staff) w.warn('未保留跨谱表位置')
  const ns = notes(e),
    ties = ns.filter((n) => w.starts.has(n.id))
  supported(!ties.length || ties.length === ns.length, '无法写出和弦内部分延音')
  const abc = fmt === 'abc'
  return (
    '('.repeat(w.opens.get(e.id) ?? 0) +
    (!abc && ties.length ? '(' : '') +
    s +
    (abc && ties.length ? '-' : '') +
    ')'.repeat(w.closes.get(e.id) ?? 0) +
    (!abc && ns.some((n) => w.stops.has(n.id)) ? ')' : '')
  )
}
export function lyricLines(w: Writer, slots: Event[], fmt: Dialect, firstBar = 1) {
  const verses = new Set<number>()
  for (const e of slots) w.lyrics.get(e.id)?.forEach((_, v) => verses.add(v))
  const lines: string[] = []
  for (const v of [...verses].sort((a, b) => a - b)) {
    let extending = false
    const tokens = slots.map((e) => {
      const s = w.lyrics.get(e.id)?.get(v)
      if (fmt === 'abc') {
        const op = w.extensions.get(e.id)?.get(v)
        if (op === 'start') extending = true
        else if (extending) {
          if (op === 'stop') extending = false
          return '_'
        }
      }
      if (!s) return fmt === 'abc' ? '*' : fmt === 'fanqie' ? '@' : '/'
      check(!/[\r\n{}]/.test(s), '歌词含保留字符')
      if (fmt === 'abc') {
        check(!/[%*_|~\\]/.test(s), 'ABC 歌词含保留字符')
        return s.replaceAll('-', '\\-').replaceAll(' ', '~')
      }
      return /^\p{Script=Han}$/u.test(s) ? s : '{' + s + '}'
    })
    if (fmt === 'abc' && v !== lines.length + 1) w.warn('ABC 歌词段号已重新连续编号')
    lines.push(
      (fmt === 'abc' ? 'w:' : fmt === 'fanqie' ? 'C' + v + ':' : 'W' + v + '@' + firstBar + ',1:\r\n') +
        tokens.join(fmt === 'abc' ? ' ' : ''),
    )
  }
  return lines
}
export function textHeader(s?: string | null) {
  return s?.replace(/[\r\n]+/g, ' ') ?? ''
}
