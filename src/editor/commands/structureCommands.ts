import type { Editor } from '../../core/edit'
import type { Command } from '../../core/snapshot'
import { update } from '../../core/commands'
import { meter } from '../../notation/types'
import { dynamics } from '../../core/score'

type Level = 'voice' | 'staff' | 'part'
type Target = { voice: number; staff: number; part: number }

function repeatAt(ed: Editor, bar: number, voice: number) {
  const music = ed.score.snapshot.score.body.Music
  const measure = music?.measures[bar]
  if (!music || !measure) return
  const first = measure.voices[voice]?.[0]
  if (!first || !('Event' in first) || first.Event.kind !== 'RepeatBar') return
  const group = music.groups.find(g => g.voice === voice && g.kind === 'RepeatBars' &&
    music.measures.findIndex(b => b.id === g.start) <= bar && music.measures.findIndex(b => b.id === g.end) >= bar)
  return { voice, measure: measure.id, group: group?.id }
}

// 仅展开受这次插删影响的相对引用，整组重复只展开一次。
export function affectedRepeats(ed: Editor, index: number, insert: boolean) {
  const music = ed.score.snapshot.score.body.Music!
  const commands: Command[] = []
  const expanded = new Set<number>()
  for (let i = index + Number(!insert); i < music.measures.length; i++) {
    for (const key of Object.keys(music.measures[i].voices)) {
      const voice = Number(key)
      const repeat = repeatAt(ed, i, voice)
      if (!repeat) continue
      const group = music.groups.find(g => g.id === repeat.group)
      const span = group ? music.measures.findIndex(b => b.id === group.end) -
        music.measures.findIndex(b => b.id === group.start) + 1 : 1
      const source = i - span
      if (source >= index + Number(!insert) || !music.measures[source]?.voices[voice]?.length) continue
      if (group) {
        if (!expanded.has(group.id)) commands.push({ type: 'expandRepeat', group: group.id })
        expanded.add(group.id)
      } else commands.push({ type: 'expandBar', voice, measure: repeat.measure })
    }
  }
  return commands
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
  return {
    currentRepeat,
    affectsRepeat(bar: number, action: 'before' | 'after' | 'delete') {
      const ed = read()
      return !ed.symbols && affectedRepeats(ed, bar + Number(action === 'after'), action !== 'delete').length > 0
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
    getLyricEnd(index: number, verse: number) {
      const end = lyricAt(index, verse)?.kind.Lyric?.end
      return end ? read().score.notes.findIndex(note => note.id === end) : index
    },
    setLyricEnd(index: number, verse: number, last: number) {
      const old = lyricAt(index, verse)
      const items = read().score.timeline.items
      const end = items[last]
      if (!old || !end || last < index || items[index].lane !== end.lane || end.grace ||
          (!end.note.pitches.length && end.note.kind !== 'rhythm')) return false
      return active().apply(update(old.id, { Lyric: { ...old.kind.Lyric, end: last === index ? null : end.note.id } }))
    },
    getLyricPosition(index: number, verse: number) { return lyricAt(index, verse)?.kind.Lyric?.position ?? '' },
    setLyricPosition(index: number, verse: number, position: string) {
      const old = lyricAt(index, verse)
      return !!old && active().apply(update(old.id, { Lyric: { ...old.kind.Lyric, position: position || null } }))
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
      if (!ed.note?.pitches.length) return false
      const input = { kind: { chord: [{ step, octave, alter }] }, duration: { unit, dots: 0 } }
      return ed.apply({ type: 'grace', event: ed.note.id, after, input })
    },
    groupMeasures(kind: 'MultiRest' | 'RepeatBars') {
      const ed = active()
      const { first, last, contiguous } = ed.selection
      const { items, bars } = ed.score.timeline
      const a = items[first], b = items[last]
      if (!contiguous || !a || !b || a.voice !== b.voice || a.bar >= b.bar) return false
      return ed.apply({ type: 'groupBars', voice: a.voice, start: bars[a.bar].id, end: bars[b.bar].id, kind })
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
      const anchor = { Fixed: [measure, { num, den }] }
      const staff = ed.score.snapshot.score.body.Music?.parts.flatMap(p => p.voices).find(v => v.id === voice)?.staff
      if (staff === undefined) throw Error('请选择目标声部')
      const scope = name === 'tempo' ? 'Global' : name === 'toClef' ? { Staff: staff } : { Voice: voice }
      const args = dynamic ? [] : name === 'below' ? [text.trim(), 'below'] : [text.trim()]
      return ed.apply(update(undefined, { Point: { name: name === 'below' ? 'text' : name, args, anchor, scope } }), true)
    },
  }
}
