import { Session } from '@engine/nota_wasm'
import { native, readSession } from '../notation'
import type { Command, EditResult } from './snapshot'
import { dynamic, syllables, relation, plain } from './commands'
import { capabilities, selection, pickNotes, between, selectedRhythm } from './selection'
import { nearby } from './pitch'
import { unitOf, type Beat, type Duration, type Pitch, type Score, type Step } from './score'
import type { Item } from '../notation/timeline'
import type { View } from '../engine/layout'
import type { EditorPlaybackEvent, PlaybackTone } from '../engine/performance'

export type SelectionDelete = 'rest' | 'remove'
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
        this.onPreview({ type: 'preview', event: beat.id, voice: this.score.timeline.items[this.state.selected]?.voice, note, tones })
      return pitch
    } catch (e) {
      console.warn('无法试听这个音符', e)
    }
  }
  private replaced?: number
  pending?: { pitch: NoteInput; target: Beat; bar: number; voice: number; reason: string; boundary: boolean; input: ReturnType<typeof inputEvent> }

  private holdEntry(next: Item, input: ReturnType<typeof inputEvent>, boundary: boolean) {
    const pitch = typeof input.kind === 'object' ? input.kind.chord[0] : input.kind === 'rhythm' ? 'rhythm' : null
    const { note: target, voice, bar } = next
    const reason = this.session.command_reason(JSON.stringify({
      type: 'write', intent: { mode: 'confirm', event: target.id, input },
    })) ?? ''
    this.pending = { target, pitch, voice, bar, reason, boundary, input }
    this.notice = ''
  }

  resolveEntry(action: 'insert' | 'replace' | 'cancel') {
    const entry = this.pending
    if (!entry) return false
    this.pending = undefined
    if (action === 'cancel') return true
    const { voice, target, bar, input } = entry
    if (action === 'insert') {
      if (!entry.boundary) return this.apply({ type: 'insert', at: { after: this.note?.id, stay: true }, input })
      const before = this.score.timeline.bars[bar]?.id
      if (!before || !this.note) return false
      // 在同一事务内插入并续录。原小节已满，原锚点会自然进入新建的空小节。
      return this.apply([{ type: 'insertMeasure', before, voice },
        { type: 'insert', at: { after: this.note.id }, input }])
    }
    if (entry.reason) return false
    const changed = this.apply({ type: 'write', intent: { mode: 'confirm', event: target.id, input } })
    if (changed || !this.notice) this.replaced = target.id
    return changed
  }
  private handle?: Session
  get session() {
    if (!this.handle) throw Error('编辑器已释放')
    return this.handle
  }
  state: State
  notice = ''
  constructor(source: string, textOnly = true, private continuousEntry: boolean | 'overwrite' = false) {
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
  // 连续录入的空白起始小节只提供落音位置，保留底层计时诊断。
  get emptyStart() {
    const { bars, items, voices } = this.score.timeline
    return this.continuousEntry && bars.length === 1 && !items.length && voices.size === 1
  }
  get note(): Beat | undefined {
    return this.score.notes[this.state.selected]
  }
  get selection() {
    return selection(this.state)
  }
  get allowed() {
    return this.state.lane ? this.score.timeline.lanes.get(this.state.lane) : undefined
  }
  get eventIds() {
    return this.selection.indices.map(i => this.score.notes[i].id)
  }
  get capabilities() {
    return capabilities(this.session, this.score, this.eventIds)
  }
  get linkable() {
    return !this.symbols && !!this.note && !this.capabilities.link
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
    this.replaced = undefined
    this.pending = undefined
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
      this.replaced = undefined
      this.pending = undefined
      this.state = initial(readSession(this.session))
      this.notice = ''
      return true
    }
    return false
  }
  replaceScore(score: string) {
    this.replaced = undefined
    native(() => this.session.replace_score(score))
    this.pending = undefined
    this.state = initial(readSession(this.session))
    this.notice = ''
  }
  restore(data: string) {
    this.replaced = undefined
    native(() => this.session.restore(data))
    this.pending = undefined
    this.state = initial(readSession(this.session))
    this.notice = ''
  }
  private refresh(history = false, deferSource = false) {
    // 改音高不改变谱头。已有写谱错误时立即重试，避免沿用过期的错误。
    const deferred = deferSource && !this.score.sourceError ? { explicit: this.score.notation.explicit } : undefined
    const score = readSession(this.session, deferred)
    const s = score.snapshot.selection
    const indices = s.events.map((id) => score.timeline.byId.get(id)?.index ?? -1).filter((i) => i >= 0)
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
    if (this.pending) return false
    const command = Array.isArray(commands) ? { type: 'batch', commands } : commands
    try {
      const ids = this.eventIds
      const { tone, measure, group, lane } = this.state
      const voice = this.state.voice ?? (lane && !ids.length ? this.score.timeline.voices.get(lane) : undefined)
      const mark = this.state.symbolCursor ? this.score.notation.tail[this.state.symbolCursor - 1].id : undefined
      this.session.select(JSON.stringify({ events: ids, note: tone, measure, group, voice, mark }))
      const before = this.note
      const result: EditResult = JSON.parse(this.session.apply(JSON.stringify(command)))
      // 核心没有写入时会返回下一小节的首事件。工作台保留原光标和本次输入直至用户决定。
      const entry = command.type === 'write' ? (command.intent as { input: ReturnType<typeof inputEvent> }) : command
      if (this.continuousEntry === true && (command.type === 'insert' || command.type === 'write') && !result.changed && result.warnings.length && before) {
        const next = this.score.timeline.byId.get(result.selection.events[0])
        if (next && next.bar === this.score.timeline.items[this.state.selected].bar + 1) {
          this.holdEntry(next, entry.input as ReturnType<typeof inputEvent>, true)
          return false
        }
      }
      this.notice = result.warnings.join('。')
      this.refresh(!result.changed && result.warnings.length > 0, command.type === 'setPitch')
      if (this.onPreview && audition && result.changed && this.note &&
          (Array.isArray(commands) ? commands : [commands]).some(c =>
            ['insert', 'replace', 'write', 'setPitch', 'addNote', 'deleteNote'].includes(c.type))) {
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
    if (this.pending) { this.pending = undefined; return }
    if (this.session.undo()) {
      this.notice = ''
      this.refresh(!this.continuousEntry)
    }
  }
  redo() {
    if (this.pending) { this.pending = undefined; return }
    if (this.session.redo()) {
      this.notice = ''
      this.refresh(!this.continuousEntry)
    }
  }
  selectMeasure(measure: number, voice?: number) {
    this.select(-1)
    this.state = { ...this.state, measure, voice }
  }
  select(index: number, extend = false, tone?: number) {
    this.replaced = undefined
    this.pending = undefined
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
    const group = this.note ? capabilities(this.session, this.score, [this.note.id]).tuplets.resume : null
    this.state = {
      ...this.state,
      entering: true,
      chording: false,
      pencil,
      extent: undefined,
      picks: undefined,
      group: group ?? undefined,
    }
  }
  edit(patch: Pick<Partial<Beat>, 'dynamic' | 'lyrics'>) {
    if (!this.note) return
    const { items } = this.score.timeline
    if ('dynamic' in patch) return this.apply(this.selection.indices.flatMap((i) => dynamic(items[i], patch.dynamic)))
    if (patch.lyrics) return this.apply(syllables(this.note.id, patch.lyrics))
  }
  canDot(duration: Duration) {
    return this.symbols || unitOf(duration) <= this.capabilities.maxDottedUnit
  }
  rhythm(duration: Duration, dotted = this.state.dotted) {
    dotted = dotted && this.canDot(duration)
    if (this.state.entering || !this.note || this.capabilities.inputDuration) {
      const changed = duration !== this.state.duration || dotted !== this.state.dotted
      this.state = { ...this.state, duration, dotted }
      return changed
    }
    return this.apply({ type: 'rhythm', events: this.eventIds, duration: { unit: unitOf(duration), dots: Number(dotted) } })
  }
  insert(pitch: NoteInput, index = this.cursor, before = false, empty?: { measure: number; voice?: number }, enter = false) {
    if (this.pending || this.score.notation.tail.length) return
    const { group, measure } = this.state
    const target = this.score.notes[before ? index : index - 1]
    const laneVoice = this.state.lane ? this.score.timeline.voices.get(this.state.lane) : undefined
    const voice = this.state.voice ?? laneVoice
    const position = empty ? { ...empty, stay: true } : group
      ? { group }
      : measure && !this.note
        ? { measure, voice, stay: true }
        : target && (!laneVoice || this.score.timeline.items[before ? index : index - 1]?.voice === laneVoice)
          ? { [before ? 'before' : 'after']: target.id }
          : { voice }
    const at = this.continuousEntry === 'overwrite' ? { ...position, overwrite: true } : position
    const input = inputEvent(pitch, this.state)
    // 只有刚刚明确选择了替换时才逐音确认。主动在节内插入仍直接执行。
    if (this.replaced && target?.id === this.replaced && !before && !empty && !group) {
      const current = this.score.timeline.items[index - 1]
      const next = this.score.timeline.bars[current.bar].items.find(t => t.voice === current.voice && t.index > current.index)
      if (next) return this.holdEntry(next, input, false)
    }
    if (enter && this.note) this.apply({ type: 'write', intent: { mode: { enter: at }, event: this.note.id, input } })
    else this.apply({ type: 'insert', at, input })
  }
  letter(step: Step | number, chord = false) {
    const add = chord && !!this.note?.pitches.length
    const pitch = nearby(this, step, add)
    if (pitch.octave > 8 || pitch.octave < 0) return
    if (add) this.apply({ type: 'addNote', event: this.note!.id, pitch })
    else this.write(pitch)
  }
  write(pitch: NoteInput) {
    if (this.state.entering || !this.note) {
      if (!this.state.entering && !this.state.chording) this.input(true, false)
      this.insert(pitch, this.cursor, false, undefined, true)
      return
    }
    this.apply({ type: 'write', intent: {
      mode: this.state.chording ? 'toggleTone' : 'overwrite', event: this.note.id,
      events: this.eventIds, note: this.state.tone, input: inputEvent(pitch, this.state),
      natural: !!pitch && pitch !== 'rhythm' && !!pitch.natural,
    } })
  }
  overwriteRest(event: number, pitch: NoteInput) {
    const input = inputEvent(pitch, this.state)
    if (this.continuousEntry === 'overwrite')
      return this.apply({ type: 'insert', at: { before: event, overwrite: true }, input })
    return this.apply({ type: 'write', intent: { mode: 'overwrite', event, input } })
  }
  replacePitch(pitch: Pitch, index?: number) {
    if (!this.note) return
    const note = index === undefined ? this.state.tone : this.note.pitches[index]?.id
    if (index !== undefined && note === undefined) return
    return this.apply({ type: 'write', intent: {
      mode: 'pitch', event: this.note.id, note, input: inputEvent(pitch, this.state), natural: !!pitch.natural,
    } })
  }
  // 整节无音时才能用退格移除小节，不能连带删除其他谱表的音乐。
  get emptyMeasure() {
    const { bars, items } = this.score.timeline
    if (bars.length < 2 || (!this.note && this.state.measure == null) || this.selection.count > 1) return
    const current = items[this.state.selected]
    if (current && (current.note.pitches.length || this.state.entering)) return
    const bar = current ? bars[current.bar] : bars.find(b => b.id === this.state.measure)
    if (!bar) return
    if (current && bar.items.some(t => t.voice === current.voice && t.index !== current.index)) return
    if (bar.items.every(({ note }) => !note.hidden && !note.pitches.length &&
      (!note.kind || note.kind === 'barRest' || note.kind === 'blankBar'))) return bar.id
  }
  remove(mode: SelectionDelete = 'rest') {
    const measure = this.emptyMeasure
    if (measure != null && (!this.note || mode !== 'remove')) return this.apply({ type: 'editMeasure', action: 'delete', measure })
    if (!this.note) return
    return this.apply({ type: 'erase', events: this.eventIds, note: this.state.tone,
      mode: this.state.entering ? 'backspace' : mode })
  }
  get linked() {
    return this.symbols ? undefined : this.capabilities.linked ?? undefined
  }
  slur() {
    if (this.linkable) this.apply(relation({ kind: 'slur', events: this.eventIds }))
  }
}
