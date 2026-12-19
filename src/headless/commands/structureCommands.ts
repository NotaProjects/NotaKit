import type { Editor } from '../../core/edit'
import { relation } from '../../core/commands'
import { meter } from '../../notation/types'
import { dynamics } from '../../core/score'

type Level = 'voice' | 'staff' | 'part'
type Target = { voice: number; staff: number; part: number }

type Repeat = { voice: number; measure: number; group?: number; measures: number[] }
type MeasurePreview = { measure: number; affected: Repeat[]; policies: ('expand' | 'relative')[] }

function repeatAt(ed: Editor, bar: number, voice: number): Repeat | undefined {
  const measure = ed.score.timeline.bars[bar]?.id
  if (measure && !ed.symbols) return JSON.parse(ed.session.repeat_at(measure, voice)) ?? undefined
}

export function structureCommands(active: () => Editor, read: () => Editor) {
  function currentRepeat(bar?: number, at?: number) {
    const ed = read()
    const item = ed.score.timeline.items[at ?? ed.state.selected]
    if (item) return repeatAt(ed, bar ?? item.bar, item.voice)
    if (at === undefined && bar !== undefined && ed.state.voice) return repeatAt(ed, bar, ed.state.voice)
  }
  function lyricAt(index: number, verse: number) {
    const score = read().score
    const start = score.notes[index]?.id
    return score.snapshot.score.body.Music?.marks.find(m => m.kind.Lyric?.start === start && m.kind.Lyric?.verse === verse)
  }
  function previewMeasure(bar: number, action: 'before' | 'after' | 'delete'): MeasurePreview | undefined {
    const ed = read()
    const measure = ed.score.timeline.bars[bar]?.id
    if (measure && !ed.symbols) return JSON.parse(ed.session.preview_measure(measure, JSON.stringify(action)))
  }
  return {
    currentRepeat,
    previewMeasure,
    affectsRepeat(bar: number, action: 'before' | 'after' | 'delete') {
      return !!previewMeasure(bar, action)?.affected.length
    },
    editRepeat(action: 'expand' | 'remove', bar?: number, at?: number) {
      const repeat = currentRepeat(bar, at)
      if (!repeat) return false
      const { group, voice, measure } = repeat
      if (action === 'remove') return !!group && active().apply({ type: 'deleteGroup', group })
      return active().apply({ type: 'expandBar', voice, measure })
    },
    getMeter(bar: number) {
      return meter(read().score.timeline.bars[bar]?.time)
    },
    navigationTargets(name: string) {
      const music = read().score.snapshot.score.body.Music
      return music?.marks.flatMap(({ kind: { Navigation: n } }) => {
        if (!n || n.name !== name) return []
        const bar = music.measures.findIndex(b => b.id === n.anchor.Start)
        return [{ label: n.label ?? '', bar }]
      }).sort((a, b) => a.bar - b.bar) ?? []
    },
    getStaves() {
      const ed = read()
      const current = ed.score.timeline.items[ed.state.selected]
      return ed.score.timeline.parts.map((s, i) => ({
        id: s.id, name: s.name, clef: s.clef, label: s.name || '谱表' + (i + 1), current: current?.staffId === s.id,
      }))
    },
    groupStaves(ids: number[], brace: boolean) {
      const ed = active()
      const staves = ed.score.snapshot.staff_order.filter(id => ids.includes(id))
      return staves.length >= 2 && ed.apply({ type: 'groupStaves', staves, brace })
    },
    displayOnStaff(staff: number) {
      const ed = active()
      const { items, parts } = ed.score.timeline
      if (!parts.some(p => p.id === staff) || !ed.selection.count) return false
      return ed.apply(ed.selection.indices.map(i => ({
        type: 'setStaff', event: items[i].note.id, staff: items[i].ownerId === staff ? undefined : staff,
      })))
    },
    getStructure(bar: number) {
      const ed = read()
      const music = ed.score.snapshot.score.body.Music
      return music?.parts.flatMap((p, i) => p.staves.flatMap((s, j) =>
        p.voices.filter(v => v.staff === s.id).map((v, k) => ({
          part: p.id, staff: s.id, voice: v.id,
          partInstrument: p.instrument, voiceInstrument: v.instrument, instrument: v.instrument ?? p.instrument,
          names: { part: p.name, staff: s.name, voice: v.name },
          partLabel: p.name || '分部' + (i + 1), staffLabel: s.name || '谱表' + (j + 1),
          voiceLabel: v.name || '声部' + (k + 1),
          label: [p.name || '分部' + (i + 1), s.name || '谱表' + (j + 1), v.name || '声部' + (k + 1)].join(' / '),
          absent: !music.measures[bar]?.voices[v.id],
          lane: [...ed.score.timeline.voices].find(([, id]) => id === v.id)?.[0],
        })))) ?? []
    },
    addStructure(level: Level, target: Target, name: string, clef: string) {
      const ed = active()
      const settings = { voice: '', clef: clef[0].toUpperCase() + clef.slice(1) }
      const command = level === 'voice' ? { type: 'addVoice', staff: target.staff, name }
        : level === 'staff' ? { type: 'addStaff', part: target.part, name, ...settings }
        : { type: 'addPart', name, staff: '', ...settings }
      if (!ed.apply(command)) return false
      const lane = [...ed.score.timeline.voices].find(([, id]) => id === ed.state.voice)
      if (lane) ed.setLane(lane[0])
      return true
    },
    setInstrument(level: 'part' | 'voice', target: Target, instrument?: string) {
      const type = level === 'part' ? 'setPartInstrument' : 'setVoiceInstrument'
      return active().apply({ type, [level]: target[level], instrument: instrument || null })
    },
    renameStructure(level: Level, target: Target, name: string) {
      const type = { part: 'renamePart', staff: 'renameStaff', voice: 'renameVoice' }[level]
      return active().apply({ type, [level]: target[level], name })
    },
    getBarNumber(bar: number) {
      return read().score.snapshot.score.body.Music?.measures[bar]?.number ?? ''
    },
    setBarNumber(bar: number, number: string) {
      const ed = active()
      const measure = ed.score.timeline.bars[bar]?.id
      return measure !== undefined && ed.apply({ type: 'setBarNumber', measure, number: number.trim() || null })
    },
    lyricTargets(event: number, verse: number): { writable: number[]; ends: number[] } {
      return JSON.parse(read().session.lyric_targets(event, verse))
    },
    getLyricEnd(index: number, verse: number) {
      const end = lyricAt(index, verse)?.kind.Lyric?.end
      return end ? read().score.timeline.byId.get(end)?.index ?? -1 : index
    },
    setLyricEnd(index: number, verse: number, last: number) {
      const notes = read().score.notes
      const start = notes[index]?.id, end = notes[last]?.id
      return !!start && !!end && active().apply(relation({ kind: 'lyricEnd', start, verse, end }))
    },
    getLyricPosition(index: number, verse: number) { return lyricAt(index, verse)?.kind.Lyric?.position ?? '' },
    setLyricPosition(index: number, verse: number, position: string) {
      const start = read().score.notes[index]?.id
      return !!start && active().apply(relation({ kind: 'lyricPosition', start, verse, position: position || null }))
    },
    deleteStructure(level: Level, target: Target) {
      const ed = active()
      const changed = ed.apply(level === 'voice' ? { type: 'deleteVoice', voice: target.voice }
        : level === 'staff' ? { type: 'deleteStaff', staff: target.staff } : { type: 'deletePart', part: target.part })
      if (changed) ed.setLane('')
      return changed
    },
    setAbsent(bar: number, voice: number, absent: boolean) {
      const ed = active()
      const measure = ed.score.timeline.bars[bar]?.id
      if (!measure || !ed.apply({ type: 'setAbsent', measure, voice, absent })) return false
      if (!absent) {
        const lane = [...ed.score.timeline.voices].find(([, id]) => id === voice)
        if (lane) ed.setLane(lane[0])
        ed.selectMeasure(measure, voice)
      }
      return true
    },
    hiddenRests() {
      return read().score.timeline.items.filter(t => t.note.hidden).map(t => ({ index: t.index, bar: t.bar, lane: t.lane }))
    },
    setRestHidden(index: number, hidden: boolean) {
      const ed = active()
      const note = ed.score.notes[index]
      return !!note && ed.apply({ type: 'setHidden', event: note.id, hidden })
    },
    insertGrace(step: string, octave: number, alter: number, unit: number, after: boolean) {
      const ed = active()
      if (!ed.note || ed.capabilities.insertGrace) return false
      const input = { kind: { chord: [{ step, octave, alter }] }, duration: { unit, dots: 0 } }
      return ed.apply({ type: 'grace', event: ed.note.id, after, input })
    },
    groupMeasures(kind: 'MultiRest' | 'RepeatBars') {
      const ed = active()
      if (ed.symbols) return false
      const group = ed.capabilities.groupBars
      return 'Ok' in group && ed.apply({ type: 'groupBars', ...group.Ok, kind })
    },
    copyToMeasure(bar: number, voice: number) {
      const ed = active()
      const { first, last, contiguous } = ed.selection
      const measure = ed.score.timeline.bars[bar]?.id
      if (!measure || first < 0 || !contiguous) return false
      return ed.apply({ type: 'copyRange', start: ed.score.notes[first].id, end: ed.score.notes[last].id, at: { voice, measure } })
    },
    moveToVoice(voice: number) {
      const ed = active()
      const { first, last, contiguous } = ed.selection
      if (first < 0 || !contiguous) return false
      return ed.apply({ type: 'moveToVoice', voice, start: ed.score.notes[first].id, end: ed.score.notes[last].id })
    },
    addFixedMark(bar: number, voice: number, offset: string, name: string, text: string) {
      const ed = active()
      const measure = ed.score.timeline.bars[bar]?.id
      const [num, den = 1] = offset.split('/').map(Number)
      if (!measure || !/^\d+(\/\d+)?$/.test(offset) || !Number.isSafeInteger(num) || !Number.isSafeInteger(den) || !den)
        throw Error('请填写从小节起点算起的时值，如 0 或 1/4')
      const dynamic = dynamics.some(d => d === name)
      if (!dynamic && !text.trim()) throw Error('请填写记号内容')
      const args = dynamic ? [] : name === 'below' ? [text.trim(), 'below'] : [text.trim()]
      return ed.apply(relation({ kind: 'fixed', name: name === 'below' ? 'text' : name, args, measure, voice, offset: { num, den } }), true)
    },
  }
}
