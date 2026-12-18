import { wholeBars, copyMusic, pasteMusic, type MusicClip } from './clipboard'
import { affectedRepeats, structureCommands } from './structureCommands'
import type { PageOptions, PrintFonts, ScoreHeader } from '../../engine/input'
import type { Editor } from '../../core/edit'
import { point, remove, update } from '../../core/commands'
import { unitOf } from '../../core/score'
import { pitchName } from '../../core/pitch'
import { addMark, boundaryCommand, lineName, marksAt } from '../../notation/modify'
import { tupletAt } from '../../notation/tuplets'
import { changeSignature, localSettings } from './signatureCommands'
import type { Signature, ToolPage } from '../controls/toolbar/toolPage'
import { insert } from '../symbols/input'

export type ScoreTarget = Pick<ToolPage, 'bar' | 'at' | 'staff' | 'before' | 'mark'>
export type PrintOptions = PageOptions & { fonts?: PrintFonts; hide?: readonly string[]; width?: string; bar_numbers?: 'system' | 'off' | { every: number }; lines?: 'auto' | 'phrase' | { fixed: number }; line_gap?: string }
const breakKinds = { Auto: 'auto', Line: 'line', Page: 'page' } as const
export type MeasureBreak = typeof breakKinds[keyof typeof breakKinds]
const batch = new Set(['accent', 'marcato', 'staccato', 'staccatissimo', 'tenuto', 'fermata',
  'courtesy', 'blank', 'rhythm', 'doubleDot'])

// 界面只传音乐语义和操作目标，底层 ID、命令批次和撤销边界在这里处理。
export function createNotationCommands(active: () => Editor, read: () => Editor) {
  function measureIndex(ed: Editor) {
    const { items, bars } = ed.score.timeline
    const selected = ed.selection.indices.map(i => items[i].bar)
    if (selected.length) return selected.every(i => i === selected[0]) ? selected[0] : undefined
    const index = bars.findIndex(b => b.id === ed.state.measure)
    if (index >= 0) return index
  }
  function barVoice(ed: Editor, at?: number) {
    const tl = ed.score.timeline
    return (at === undefined ? undefined : tl.items[at]?.voice) ??
      tl.voices.get(ed.state.lane ?? '') ?? tl.voices.values().next().value
  }
  function tempo(ed: Editor, mark?: number) {
    const target = ed.score.timeline.items[ed.state.selected]
    const id = mark ?? target?.marks.find(m => m.name === 'tempo')?.id
    return ed.score.snapshot.score.body.Music?.marks.find(m => m.id === id && m.kind.Point?.name === 'tempo')
  }
  function tuplets(ed: Editor) {
    const { first, last, count } = ed.selection
    const current = tupletAt(ed.score, first)
    const existing = current && (count === 1 || (first === current.first && last >= current.last)) ? current : undefined
    const previous = !existing && count === 1 ? tupletAt(ed.score, first - 1) : undefined
    const adjacent = previous?.canExtend && previous.last + 1 === first ? previous : undefined
    return { existing, adjacent }
  }
  return {
    ...structureCommands(active, read),
    selectedMeasures() { return wholeBars(read()) },
    copyMusic(bar?: number) { return copyMusic(read(), bar) },
    pasteMusic(clip: MusicClip, after?: number) { return pasteMusic(active(), clip, after) },
    selectTarget(event?: number, measure?: number) {
      const ed = active()
      if (measure) {
        const index = ed.score.timeline.bars.findIndex(b => b.id === measure)
        if (index < 0) return false
        ed.selectMeasure(measure)
        return true
      }
      const index = ed.score.notes.findIndex(n => n.id === event)
      if (index < 0) return false
      if (!ed.selection.indices.includes(index)) ed.select(index)
      return true
    },
    getSignature(target: ScoreTarget = {}) {
      const data = localSettings(read().score, target)
      return { ...data, header: { ...data.header } }
    },
    setSignature(field: Signature, value: string, target: ScoreTarget = {}, cancel = false) {
      const ed = active()
      const { bar, at } = target
      if (bar !== undefined && !ed.score.timeline.bars[bar]) return false
      if (bar === undefined && at !== undefined && !ed.score.timeline.items[at]) return false
      return ed.apply(changeSignature(ed.score, target, field, value, cancel))
    },
    getHeader(): ScoreHeader {
      const { title, subtitle, lyricist, composer, arranger, credit } = read().score.snapshot.score
      return { title, subtitle, lyricist, composer, arranger, credit }
    },
    setHeader(options: ScoreHeader) {
      const ed = active()
      const { title, subtitle, lyricist, composer, arranger, credit } = ed.score.snapshot.score
      return ed.apply({ type: 'setHeader', title, subtitle, lyricist, composer, arranger, credit, ...options })
    },
    setPrint(options: PrintOptions) {
      const ed = active()
      const print = { ...ed.score.snapshot.score.print, ...options }
      if ('paper' in options && !print.paper) {
        delete print.landscape
        delete print.margins
      }
      return ed.apply({ type: 'setPrint', print })
    },
    getMeasure(bar?: number) {
      const ed = read()
      const index = bar ?? measureIndex(ed)
      if (index === undefined) return
      const measure = ed.score.timeline.bars[index]
      if (measure) return { index, count: measure.items.length, breakAfter: breakKinds[measure.right.flow] }
    },
    /** 在指定小节之后设置换行、分页或恢复自动排版。空小节也可以设置。 */
    setMeasureBreak(bar: number, value: MeasureBreak) {
      const ed = active()
      const boundary = ed.score.timeline.bars[bar]?.right
      const flow = (Object.keys(breakKinds) as (keyof typeof breakKinds)[]).find(key => breakKinds[key] === value)
      if (!boundary || !flow || boundary.flow === flow) return false
      return ed.apply({ type: 'setBoundary', boundary: boundary.id, flow })
    },
    getBarline(bar: number, before = false) {
      const boundary = read().score.timeline.bars[bar]?.[before ? 'left' : 'right']
      return boundary && lineName(boundary.line)
    },
    setBarline(bar: number, value: string, before = false) {
      const ed = active()
      const measure = ed.score.timeline.bars[bar]
      return !!measure && ed.apply(boundaryCommand(measure[before ? 'left' : 'right'], value), true)
    },
    selectMeasure(bar: number, at?: number) {
      const ed = active()
      const tl = ed.score.timeline
      const measure = tl.bars[bar]
      if (!measure) return
      const lane = at === undefined ? ed.state.lane : tl.items[at]?.lane
      const items = measure.items.filter(t => !lane || t.lane === lane)
      if (items.length) ed.pick(items.map(t => t.index), items[0].index)
      else ed.selectMeasure(measure.id, barVoice(ed, at))
    },
    editMeasure(bar: number, action: 'before' | 'after' | 'delete', at?: number, policy?: 'relative' | 'expand') {
      const ed = active()
      const bars = ed.score.timeline.bars
      if (!bars[bar]) return false
      const index = bar + Number(action === 'after')
      const voice = barVoice(ed, at)
      const keepRelative = policy === 'relative'
      const commands = policy === 'expand' ? affectedRepeats(ed, index, action !== 'delete') : []
      if (action === 'delete') return ed.apply([...commands, { type: 'deleteMeasure', measure: bars[bar].id, keepRelative }])
      if (!ed.apply([...commands, { type: 'insertMeasure', before: bars[index]?.id, voice, keepRelative }])) return false
      ed.selectMeasure(ed.score.timeline.bars[index].id, voice)
      return true
    },
    insertBlankMeasures(count = 1, after?: number) {
      const ed = active()
      if (!Number.isInteger(count) || count < 1 || count > 256) return false
      if (after !== undefined && !ed.score.timeline.bars[after]) return false
      return ed.apply({ type: 'insertBlankMeasures', count,
        after: after === undefined ? undefined : ed.score.timeline.bars[after].id })
    },
    clearMeasure(bar?: number) {
      const ed = active()
      const index = bar ?? measureIndex(ed)
      const current = index === undefined ? undefined : ed.score.timeline.bars[index]
      return !!current?.items.length && ed.apply({ type: 'clearMeasure', measure: current.id })
    },
    getFingers(mark?: number) {
      const ed = read()
      const marks = ed.score.snapshot.score.body.Music?.marks ?? []
      return (ed.note?.pitches ?? []).map(p => {
        const fingers = marks.filter(m => m.kind.Finger?.note === p.id)
        const existing = fingers.find(m => m.id === mark) ?? fingers[0]
        return { id: p.id!, name: pitchName(p), mark: existing?.id, text: existing?.kind.Finger?.text }
      })
    },
    setFinger(value?: number, tone?: number, mark?: number) {
      const ed = active()
      const note = tone ?? ed.state.tone ?? ed.note?.pitches[0]?.id
      if (!note || !ed.note?.pitches.some(p => p.id === note)) return false
      const id = ed.score.snapshot.score.body.Music?.marks.find(m =>
        m.kind.Finger?.note === note && (mark === undefined || m.id === mark))?.id
      if (value === undefined && !id) return false
      ed.select(ed.state.selected, false, note)
      return ed.apply(value === undefined ? remove(id!) : update(id, { Finger: { note, text: String(value) } }))
    },
    getTempo(mark?: number) {
      const existing = tempo(read(), mark)
      if (!existing) return
      const [value, length = 'unit=4'] = existing.kind.Point!.args
      return { bpm: Number(value), unit: parseInt(length.slice(5), 10), dots: length.split('.').length - 1 }
    },
    setTempo(bpm: number | null, unit = 4, dots = 0, mark?: number) {
      const ed = active()
      const existing = tempo(ed, mark)
      if (bpm === null) return !!existing && ed.apply(remove(existing.id), true)
      const target = ed.score.timeline.items[ed.state.selected]
      if (!Number.isInteger(bpm) || bpm < 1 || bpm > 65535 || !Number.isInteger(dots) || dots < 0 || dots > 2) return false
      if (!existing && (!target || mark !== undefined)) return false
      const args = [String(bpm)]
      if (unit !== 4 || dots) args.push('unit=' + unit + '.'.repeat(dots))
      return ed.apply(existing ? update(existing.id, { Point: { ...existing.kind.Point, args } })
        : point(target, 'tempo', args), true)
    },
    getAnnotation(mark: number) {
      const kind = read().score.snapshot.score.body.Music?.marks.find(m => m.id === mark)?.kind
      return { name: kind?.Point?.name ?? kind?.Navigation?.name ?? '', args: [...(kind?.Point?.args ?? [])] }
    },
    setAnnotation(mark: number, text: string | null) {
      const ed = active()
      const data = ed.score.snapshot.score.body.Music?.marks.find(m => m.id === mark)?.kind.Point
      if (!data && text !== null) return false
      return ed.apply(text === null ? remove(mark)
        : update(mark, { Point: { ...data, args: [text, ...data!.args.slice(1)] } }), true)
    },
    getTuplets() { return tuplets(read()) },
    setTuplet(count: number, normal: number, action: 'apply' | 'extend' | 'remove' = 'apply', bracket?: boolean | null) {
      const ed = active()
      const { existing, adjacent } = tuplets(ed)
      const extend = action === 'extend'
      const group = extend ? adjacent ?? existing : existing
      const first = group?.first ?? ed.selection.first
      const last = extend && group ? group.last + 1 : group && ed.selection.count === 1 ? group.last : ed.selection.last
      if (first < 0 || (action !== 'apply' && !group)) return false
      if (extend && !group?.canExtend) return false
      if (action === 'apply' && ![count, normal].every(n => Number.isInteger(n) && n > 0 && n < 1000)) return false
      if (existing && action === 'apply' && existing.count === count && existing.normal === normal &&
          (ed.selection.count === 1 || existing.last === last) && bracket !== undefined) {
        return ed.apply({ type: 'setTupletBracket', group: existing.id, bracket }, true)
      }
      const notes = ed.score.notes
      const commands = []
      if (group && extend) commands.push({ type: 'absorbNext', group: group.id })
      else {
        if (group) commands.push({ type: 'ungroup', group: group.id })
        if (action !== 'remove') commands.push({ type: 'tuplet', start: notes[first].id, end: notes[last].id,
          actual: count, normal, bracket: bracket === undefined ? group?.bracket : bracket, unit: group?.unit ?? unitOf(notes[first].duration) })
      }
      const changed = ed.apply(commands, true)
      if (action !== 'remove' && (extend || tupletAt(ed.score, last)?.missing)) ed.select(last)
      return changed
    },
    setAccidentalDisplay(note: number, accidental: 'Force' | 'Courtesy' | 'Auto') {
      const ed = active()
      const pitch = ed.note?.pitches.find(p => p.id === note)
      if (!pitch) return false
      return ed.apply({ type: 'setAccidental', note, accidental })
    },
    getMarks() {
      const ed = read()
      return marksAt(ed.score, ed.state.selected).map(({ name, args }, index) => ({ name, args: [...args], index }))
    },
    removeMark(index: number) {
      const ed = active()
      const entry = marksAt(ed.score, ed.state.selected)[index]
      return !!entry && ed.apply(entry.remove, true)
    },
    setMark(name: string, args: readonly string[] = [], range = false) {
      const ed = active()
      if (ed.symbols) return !!insert(ed, name)
      const { measure, voice, selected, tone } = ed.state
      if (name === 'blankBar' && !ed.note) return ed.apply(measure
        ? { type: 'fillBar', measure, voice, kind: name } : { type: 'insertBlankMeasures' })
      const { indices, first, last } = ed.selection
      if (!ed.note) return false
      const commands = batch.has(name) && indices.length > 1
        ? indices.slice().reverse().flatMap(i => addMark(ed.score, i, i, name, [...args]))
        : addMark(ed.score, range ? first : selected, last, range ? name + '*' : name, [...args], tone)
      return ed.apply(commands, true)
    },
  }
}
