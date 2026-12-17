import { Session } from '@engine/nota_wasm'
import { native, readSession } from '../notation'
import { type Command } from './snapshot'
import { dynamic, syllables, update, setPitch, plain, remove } from './commands'
import { canLink, selection, pickNotes, lanes, between, selectedRhythm } from './selection'
import { chordTone, nearby } from './pitch'
import { unitOf, type Beat, type Duration, type Pitch, type Score, type Step } from './score'
import { tupletAt } from '../notation/tuplets'
import { addMark } from '../notation/modify'
import type { View } from '../engine/layout'
import type { EditorPlaybackEvent, PlaybackTone } from '../engine/performance'

type NoteInput = Pitch | 'rhythm' | null

function inputEvent(pitch: NoteInput, { duration, dotted }: State) {
  return {
    kind: pitch === 'rhythm' ? 'rhythm' : pitch ? { chord: [plain(pitch)] } : 'rest',
    duration: { unit: unitOf(duration), dots: Number(dotted) },
  }
}

export interface State {
  score: Score
  selected: number
  extent?: number
  picks?: number[]
  lane?: string
  symbolCursor?: number
  entering: boolean
  chording?: boolean
  pencil?: boolean
  duration: Duration
  dotted: boolean
  group?: number
  tone?: number
  measure?: number
  voice?: number
}
function initial(score: Score): State {
  return { score, symbolCursor: score.notation.tail.length || undefined, selected: -1, entering: false, duration: 'quarter', dotted: false }
}

// Vue 只保留指针和面板所需的状态，历史、引用与正式乐谱均归 Rust 会话。
export class Editor {
  onPreview?: (value: EditorPlaybackEvent) => void
  audition(note = this.state.tone, preview?: Command, previousPitch?: number) {
    const beat = this.note
    if (!this.onPreview || !beat || (!beat.pitches.length && beat.kind !== 'rhythm')) return
    try {
      const tones: PlaybackTone[] = JSON.parse(this.session.audition(beat.id, preview && JSON.stringify(preview)))
      const pitch = (tones.find(t => t.note === note) ?? tones[0])?.pitch
      if (pitch !== undefined && pitch !== previousPitch)
        this.onPreview({ type: 'preview', event: beat.id, note, tones })
      return pitch
    } catch (e) {
      console.warn('无法试听这个音符', e)
    }
  }
  private handle?: Session
  get session() {
    if (!this.handle) throw Error('编辑器已释放')
    return this.handle
  }
  state: State
  notice = ''
  constructor(source: string, textOnly = true) {
    this.handle = native(() => new Session(source, textOnly), source)
    this.state = initial(readSession(this.session))
  }
  dispose() {
    const handle = this.handle
    this.handle = undefined
    handle?.free()
  }
  get score() {
    return this.state.score
  }
  get note(): Beat | undefined {
    return this.score.notes[this.state.selected]
  }
  get selection() {
    return selection(this.state)
  }
  get allowed() {
    return this.state.lane ? lanes(this.score).get(this.state.lane) : undefined
  }
  get linkable() {
    return canLink(this.state)
  }
  get cursor() {
    return this.note ? this.state.selected + 1 : (this.allowed?.at(-1) ?? this.score.notes.length - 1) + 1
  }
  get canUndo() {
    return this.score.snapshot.undo
  }
  get canRedo() {
    return this.score.snapshot.redo
  }
  pick(indices: number[], focus?: number) {
    this.state = {
      ...pickNotes(this.state, indices, focus),
      chording: false,
      tone: undefined,
      voice: undefined,
      measure: undefined,
      group: undefined,
    }
  }
  toggle(index: number) {
    const { indices } = this.selection
    this.pick(indices.includes(index) ? indices.filter((i) => i !== index) : [...indices, index], index)
  }
  setLane(lane: string) {
    this.select(-1)
    this.state = { ...this.state, lane: lane || undefined }
  }
  get symbols() {
    return this.state.symbolCursor !== undefined
  }
  get single() {
    return !this.symbols && this.score.notation.header.view === 'single'
  }
  display(view: View) {
    this.session.display(view)
    this.state = { ...this.state, chording: false, score: readSession(this.session) }
  }
  receive(source: string, json = false) {
    if (native(() => this.session.receive(source, json), json ? undefined : source)) {
      this.state = initial(readSession(this.session))
      this.notice = ''
      return true
    }
    return false
  }
  replaceScore(score: string) {
    native(() => this.session.replace_score(score))
    this.state = initial(readSession(this.session))
    this.notice = ''
  }
  restore(data: string) {
    native(() => this.session.restore(data))
    this.state = initial(readSession(this.session))
    this.notice = ''
  }
  private refresh(history = false) {
    const score = readSession(this.session)
    const s = score.snapshot.selection
    const indices = s.events.map((id) => score.notes.findIndex((n) => n.id === id)).filter((i) => i >= 0)
    const index = indices[0] ?? -1
    const note = score.notes[index]
    const entering = !history && this.state.entering
    this.state = {
      ...this.state,
      score,
      lane: this.state.lane && score.timeline.voices.has(this.state.lane) &&
        (index < 0 || score.timeline.items[index].lane === this.state.lane) ? this.state.lane : undefined,
      selected: index,
      symbolCursor: this.symbols ? score.notation.tail.findIndex(t => t.id === s.mark) + 1 : undefined,
      extent: undefined,
      picks: indices.length > 1 ? indices.sort((a, b) => a - b) : undefined,
      entering,
      group: entering ? (s.group ?? undefined) : undefined,
      tone: s.note ?? undefined,
      measure: s.measure ?? undefined,
      voice: s.voice ?? undefined,
      ...selectedRhythm(this.state, note, entering || (!note && !!s.measure)),
    }
  }
  apply(commands: Command | Command[], strict = false, audition = true) {
    const command = Array.isArray(commands) ? { type: 'batch', commands } : commands
    try {
      const ids = this.selection.indices.map((i) => this.score.notes[i].id)
      const { tone, measure, group, lane } = this.state
      const voice = this.state.voice ?? (lane && !ids.length ? this.score.timeline.voices.get(lane) : undefined)
      const mark = this.state.symbolCursor ? this.score.notation.tail[this.state.symbolCursor - 1].id : undefined
      this.session.select(JSON.stringify({ events: ids, note: tone, measure, group, voice, mark }))
      const before = this.note
      const result = JSON.parse(this.session.apply(JSON.stringify(command)))
      this.notice = result.warnings.join('。')
      this.refresh(!result.changed && result.warnings.length > 0)
      if (this.onPreview && audition && result.changed && this.note &&
          (Array.isArray(commands) ? commands : [commands]).some(c =>
            ['insert', 'replace', 'setPitch', 'addNote', 'deleteNote'].includes(c.type))) {
        const changed = this.note.pitches.find(p => !before?.pitches.some(q =>
          p.id === q.id && p.step === q.step && p.octave === q.octave && p.alter === q.alter))
        this.audition(changed?.id)
      }
      return result.changed as boolean
    } catch (error) {
      if (strict) throw Error(error instanceof Error ? error.message : String(error))
      this.notice = String(error)
      return false
    }
  }
  undo() {
    if (this.session.undo()) {
      this.notice = ''
      this.refresh(true)
    }
  }
  redo() {
    if (this.session.redo()) {
      this.notice = ''
      this.refresh(true)
    }
  }
  selectMeasure(measure: number, voice?: number) {
    this.select(-1)
    this.state = { ...this.state, measure, voice }
  }
  select(index: number, extend = false, tone?: number) {
    const note = this.score.notes[index]
    if (extend && this.note && note) {
      const picks = this.state.lane ? between(this.state.selected, index, this.allowed) : undefined
      this.state = { ...this.state, entering: false, chording: false, extent: index, picks, group: undefined, tone: undefined }
      return
    }
    this.state = {
      ...this.state,
      entering: false,
      selected: note ? index : -1,
      extent: undefined,
      picks: undefined,
      measure: undefined,
      voice: undefined,
      ...selectedRhythm(this.state, note),
      tone,
      group: undefined,
    }
  }
  move(delta: number, extend = false) {
    const selected = this.state.extent ?? this.state.selected
    const indices = this.allowed ?? this.score.notes.map((_, i) => i)
    const pos = selected < 0 ? (delta > 0 ? 0 : indices.length - 1) : indices.indexOf(selected) + delta
    if (indices[pos] !== undefined) this.select(indices[pos], extend)
  }
  toggleChord() {
    if (this.single || this.symbols || this.selection.count > 1) return
    this.state = { ...this.state, chording: !this.state.chording, entering: false, pencil: false, group: undefined }
  }
  input(entering: boolean, pencil = true) {
    if (!entering) return this.select(this.state.selected)
    const g = tupletAt(this.score, this.state.selected)
    this.state = {
      ...this.state,
      entering: true,
      chording: false,
      pencil,
      extent: undefined,
      picks: undefined,
      group: g?.missing && g.last === this.state.selected ? g.id : undefined,
    }
  }
  edit(patch: Pick<Partial<Beat>, 'dynamic' | 'lyrics' | 'pitches'>) {
    if (!this.note) return
    const { items } = this.score.timeline
    if ('dynamic' in patch) return this.apply(this.selection.indices.flatMap((i) => dynamic(items[i], patch.dynamic)))
    if (patch.lyrics)
      return this.apply(
        syllables(items[this.state.selected], patch.lyrics, this.score.snapshot.score.body.Music!.marks)
      )
    if (patch.pitches) {
      const kept = new Set(patch.pitches.map((p) => p.id))
      return this.apply(this.note.pitches.filter((p) => !kept.has(p.id)).map((p) => ({ type: 'deleteNote', note: p.id })))
    }
  }
  rhythm(duration: Duration, dotted = this.state.dotted) {
    if (this.state.entering || !this.note || (this.note.kind === 'blankBar' && this.selection.count === 1)) {
      const changed = duration !== this.state.duration || dotted !== this.state.dotted
      this.state = { ...this.state, duration, dotted }
      return changed
    }
    const commands = this.selection.indices
      .slice()
      .reverse()
      .map((i) => ({
        type: 'setDuration',
        event: this.score.notes[i].id,
        duration: { unit: unitOf(duration), dots: Number(dotted) },
      }))
    return this.apply(commands)
  }
  insert(pitch: NoteInput, index = this.cursor, before = false, empty?: { measure: number; voice?: number }) {
    if (this.score.notation.tail.length) return
    const { group, measure } = this.state
    const target = this.score.notes[before ? index : index - 1]
    const laneVoice = this.state.lane ? this.score.timeline.voices.get(this.state.lane) : undefined
    const voice = this.state.voice ?? laneVoice
    const at = empty ? { ...empty, stay: true } : group
      ? { group }
      : measure && !this.note
        ? { measure, voice, stay: true }
        : target && (!laneVoice || this.score.timeline.items[before ? index : index - 1]?.voice === laneVoice)
          ? { [before ? 'before' : 'after']: target.id }
          : { voice }
    this.apply({ type: 'insert', at, input: inputEvent(pitch, this.state) })
  }
  letter(step: Step, chord = false) {
    const add = chord && !!this.note?.pitches.length
    const pitch = nearby(this.score, this.cursor, step, add)
    if (pitch.octave > 8 || pitch.octave < 0) return
    if (add) this.apply({ type: 'addNote', event: this.note!.id, pitch })
    else this.write(pitch)
  }
  write(pitch: NoteInput) {
    if (this.note?.kind === 'blankBar' && this.selection.count === 1) {
      this.apply({ type: 'replace', event: this.note.id, input: inputEvent(pitch, this.state) })
      return
    }
    if (this.state.chording) {
      if (!pitch || pitch === 'rhythm') return
      if (!this.note) return this.insert(pitch)
      if (this.note.pitches.length) {
        const existing = chordTone(this.note.pitches, pitch)
        if (!existing) this.apply({ type: 'addNote', event: this.note.id, pitch: plain(pitch) })
        else if (this.note.pitches.length > 1) this.apply({ type: 'deleteNote', note: existing.id })
        return
      }
    }
    if (this.state.entering || !this.note) {
      if (!this.state.entering) this.input(true, false)
      this.insert(pitch)
    } else if (pitch === 'rhythm') {
      const changes = this.selection.indices.filter(i => this.score.notes[i].kind !== 'rhythm')
      if (changes.length) this.apply(changes.reverse().flatMap(i => addMark(this.score, i, i, 'rhythm', [])))
    } else if (pitch && this.note.pitches.length) this.replacePitch(pitch)
    else if (pitch || this.note.pitches.length || this.note.kind) {
      const n = this.note
      const duration = { unit: unitOf(n.duration), dots: n.doubleDot ? 2 : Number(n.dotted) }
      this.apply({
        type: 'replace',
        event: n.id,
        input: { kind: pitch ? { chord: [plain(pitch)] } : 'rest', duration },
      })
    }
  }
  replacePitch(pitch: Pitch, index?: number) {
    const n = this.note
    const p =
      index !== undefined ? n?.pitches[index] : (n?.pitches.find((p) => p.id === this.state.tone) ?? n?.pitches.at(-1))
    if (!p?.id || pitch.octave < 0 || pitch.octave > 8) return
    const commands = [setPitch(p.id, pitch)]
    if (pitch.natural && pitch.alter === 0) commands.push({ type: 'setAccidental', note: p.id, accidental: 'Force' })
    return this.apply(commands)
  }
  remove() {
    const { first, indices } = this.selection
    if (!indices.length) return
    const entering = this.state.entering
    if (!this.apply({ type: 'deleteEvents', events: indices.map((i) => this.score.notes[i].id) })) return
    const at =
      this.allowed?.find((i) => i >= first) ?? this.allowed?.at(-1) ?? Math.min(first, this.score.notes.length - 1)
    if (
      this.state.measure &&
      !this.note &&
      !this.score.timeline.bars
        .find((b) => b.id === this.state.measure)
        ?.items.some((t) => t.voice === this.state.voice)
    )
      return
    if (entering) this.state = { ...this.state, selected: first - 1 }
    else this.select(at)
  }
  get linked() {
    return this.score.timeline.ranges.find((r) => r.first === this.selection.first && r.mark.name === 'slur')?.mark.id
  }
  slur() {
    if (!this.linkable) return
    const { first, last } = this.selection
    const start = this.score.notes[first].id,
      end = this.score.notes[last === first ? first + 1 : last].id
    this.apply(this.linked ? remove(this.linked) : update(undefined, { Range: { name: 'slur', args: [], start, end } }))
  }
}
