import { computed, getCurrentScope, onScopeDispose, readonly, ref, watch, type Ref } from 'vue'
import { meter } from '../../notation/types'
import type { Editor, SelectionDelete } from '../../core/edit'
import { allDurations, dynamics, steps, type Duration, type Notehead, type Pitch, type Step } from '../../core/score'
import { semitone } from '../../core/pitch'
import type { createPitchKeys } from '../keyboard/pitchKeys'
import { insert, move, erase } from '../../headless/commands/symbols'
import { createNotationCommands } from '../../headless/commands/notationCommands'

export type PitchInput = Pick<Pitch, 'step' | 'octave' | 'natural'> & { alter?: number }
export type Dynamic = typeof dynamics[number]

interface SessionInput {
  editor: Ref<Editor>
  requiresText: Ref<boolean>
  error: Ref<string>
  numeric: Ref<boolean>
  pitches: ReturnType<typeof createPitchKeys>
  zoom: Ref<number>
  width: Ref<number>
}

export function createCommands(read: () => SessionInput | undefined, options: { selectionDelete?: SelectionDelete } = {}) {
  const scope = getCurrentScope()!
  const doc = () => read()?.editor.value
  const enabled = () => {
    const ctx = read()
    return !!ctx && !ctx.error.value
  }
  function active() {
    const ctx = read()
    if (!ctx) throw Error('请等待制谱引擎就绪')
    if (ctx.error.value) throw Error(ctx.error.value)
    return ctx.editor.value
  }
  // 换行、分页属于小节边界，没有可选中的音符。选区或文档变化后不再沿用旧小节号。
  const selectedBreak = ref<number>()
  watch(() => doc()?.state, () => { selectedBreak.value = undefined }, { flush: 'sync' })
  const selection = computed(() => doc()?.selection ?? {
    first: -1, last: -1, count: 0, contiguous: true, indices: [] as number[],
  })
  const position = computed(() => {
    const ed = doc()
    if (!ed || ed.symbols) return
    if (selectedBreak.value !== undefined) return { bar: selectedBreak.value }
    const tl = ed.score.timeline
    const item = tl.items[ed.state.selected]
    if (!item) {
      const bar = tl.bars.findIndex(b => b.id === ed.state.measure)
      return bar < 0 ? undefined : { bar }
    }
    const events = tl.bars[item.bar].items.filter(t => t.lane === item.lane)
    return { bar: item.bar, index: events.indexOf(item), lane: item.lane }
  })
  // 只读投影保持同一引用，解构 state 后仍能响应载入、选音和撤销。
  const state = readonly({
    get capabilities() {
      const ed = doc()
      if (ed && !ed.symbols) return ed.capabilities
    },
    get selection() { return selection.value },
    get selectedNotes() {
      const ed = doc()
      return ed ? selection.value.indices.map(i => ed.score.notes[i]) : []
    },
    get beatIssues() {
      const ed = doc()
      return ed && !ed.emptyStart ? ed.score.timeline.issues : []
    },
    // 以当前拍号的分母为一拍，保留 Core 的分数，连音组不经过浮点累加。
    get beat() {
      const ed = doc()
      const pos = position.value
      if (!ed?.note || !pos) return
      const unit = meter(ed.score.timeline.bars[pos.bar].time)?.unit
      const start = ed.score.snapshot.timing.events[ed.note.id]?.start
      if (!unit || !start || !Number.isSafeInteger(start.num * unit) || !Number.isSafeInteger(start.den)) return
      const n = start.num * unit
      const remainder = n % start.den
      let a = start.den, b = remainder
      while (b) [a, b] = [b, a % b]
      return { number: Math.floor(n / start.den) + 1, numerator: remainder / a, denominator: start.den / a, unit }
    },
    get selectedPitches() {
      const ed = doc()
      return ed ? selection.value.indices.flatMap(i => ed.score.notes[i].pitches) : []
    },
    get selected() { return doc()?.state.selected ?? -1 },
    get selectedBreak() { return selectedBreak.value },
    get note() { return doc()?.note },
    get tone() { return doc()?.state.tone },
    get measure() { return doc()?.state.measure },
    get lane() { return doc()?.state.lane },
    get position() { return position.value },
    get sameLane() {
      const { first, last } = selection.value
      const items = doc()?.score.timeline.items
      return !items || items.slice(first, last + 1).every(t => t.lane === items[first]?.lane)
    },
    get firstSelectedBar() { return doc()?.score.timeline.items[selection.value.first]?.bar },
    get lastSelectedBar() { return doc()?.score.timeline.items[selection.value.last]?.bar },
    get lanes() {
      const ed = doc()
      return ed ? [...ed.score.timeline.lanes.keys()] : []
    },
    get currentLane() {
      const ed = doc()
      if (!ed || ed.state.lane || ed.selection.count > 1) return
      return position.value?.lane ?? [...ed.score.timeline.voices].find(([, id]) => id === ed.state.voice)?.[0]
    },
    get duration(): Duration { return doc()?.state.duration ?? 'quarter' },
    get dotted() { return !!doc()?.state.dotted },
    get entering() { return !!doc()?.state.entering },
    get chording() { return !!doc()?.state.chording },
    get linked() { return !!doc()?.linked },
    get symbols() { return !!doc()?.symbols },
    get single() { return !!doc()?.single },
    get symbolCursor() { return doc()?.state.symbolCursor },
    get symbolCount() { return doc()?.score.notation.tail.length ?? 0 },
    get numeric() { return !!read()?.numeric.value },
    get pitchKeys() { return read()?.pitches.keys.value ?? [] },
    get firstPitch() { return read()?.pitches.first.value ?? 0 },
    get accidental() { return read()?.pitches.alter.value ?? null },
    get zoom() { return read()?.zoom.value ?? 100 },
    get width() { return read()?.width.value ?? 480 },
    get structuredOnly() { return read()?.requiresText.value === false },
    get barCount() { return doc()?.score.timeline.bars.length ?? 0 },
    get playOrder() { return doc()?.score.order ?? [] },
    get orderError() { return doc()?.score.orderError },
    get pendingEntry() { return doc()?.pending },
    get notice() { return doc()?.notice ?? '' },
    get sourceError() { return doc()?.score.sourceError },
    get lyrics() {
      const ed = doc()
      if (!ed) return []
      const { items } = ed.score.timeline
      const lane = items[ed.state.selected]?.lane ?? ed.state.lane ?? items[0]?.lane
      return items.filter(t => t.lane === lane && !t.grace && (t.note.pitches.length || t.note.kind === 'rhythm'))
        .map(({ index, note }) => ({ index, note }))
    },
    get print() { return doc()?.score.snapshot.score.print ?? { hide: [] as string[] } },
  })
  const canWritePitch = () => enabled() && !state.symbols && !state.single
  const canToggleChord = () => canWritePitch() && selection.value.count <= 1
  const canRemove = () => enabled() && (state.symbols ? !!state.symbolCursor : !!state.note || selectedBreak.value !== undefined || doc()?.emptyMeasure != null)
  function setDuration(value: Duration, dotted = state.dotted) {
    if (!enabled() || !allDurations.includes(value)) return false
    if (state.symbols) return !!insert(active(), value + 'Note')
    return !!active().rhythm(value, dotted)
  }
  function writePitch(pitch: PitchInput) {
    if (!canWritePitch()) return
    const { step, octave, alter = 0, natural } = pitch
    if (!steps.includes(step) || !Number.isInteger(octave) || octave < 0 || octave > 8 ||
        !Number.isInteger(alter) || Math.abs(alter) > 2) throw RangeError('无效音高')
    active().write({ step, octave, alter, natural })
  }
  const notation = createNotationCommands(active, () => {
    const ed = doc()
    if (!ed) throw Error('请等待制谱引擎就绪')
    return ed
  })
  return {
    ...notation,
    get state() { return state },
    onDocumentChange(listener: () => void) {
      if (!scope.active) throw Error('编辑器已释放')
      const stop = scope.run(() => watch(() => doc()?.score, (next, previous) => {
        if (next && previous) listener()
      }))!
      // 异步订阅跟随编辑器释放，组件内的订阅也跟随调用方卸载。
      if (getCurrentScope() && getCurrentScope() !== scope) onScopeDispose(stop)
      return stop
    },
    get canWritePitch() { return canWritePitch() },
    get canToggleChord() { return canToggleChord() },
    get canRemove() { return canRemove() },
    get canSetDynamic() { return enabled() && (state.symbols || !!state.note) },
    get canSlur() { return enabled() && !!doc()?.linkable },
    get canSetDotted() { return enabled() && (state.symbols || !!doc()?.canDot(state.duration)) },
    select(index: number, extend = false, tone?: number) {
      const ed = active()
      if (index === -1 || ed.score.notes[index]) ed.select(index, extend, tone)
    },
    selectBreak(bar: number) {
      const measure = notation.getMeasure(bar)
      if (!measure || measure.breakAfter === 'auto') return false
      active().select(-1)
      selectedBreak.value = bar
      return true
    },
    selectNotes(indices: readonly number[], focus?: number) {
      const ed = active()
      if (indices.every(i => ed.score.notes[i])) ed.pick([...indices], focus)
    },
    moveSelection(delta: number, extend = false) { active().move(delta, extend) },
    setLane(lane: string) { active().setLane(lane) },
    setEntering(value: boolean) { if (enabled() && !state.symbols) active().input(value) },
    setChordMode(value: boolean) { if (canToggleChord() && state.chording !== value) active().toggleChord() },
    resolveEntry(action: 'insert' | 'replace' | 'cancel') { return active().resolveEntry(action) },
    setScoreMode(mode: 'jianpu' | 'staff' | 'single' | 'mixed') {
      return active().apply({ type: 'setView', view: { jianpu: 'Jianpu', staff: 'Staff', single: 'Single', mixed: 'Mixed' }[mode] })
    },
    setDuration,
    setDotted(value: boolean) {
      if (!enabled() || (!state.symbols && !active().canDot(state.duration))) return false
      return state.symbols ? !!insert(active(), 'dot') : setDuration(state.duration, value)
    },
    writePitch,
    writeKey(key: string, chord = false) {
      if (!canWritePitch() || !/^[a-g1-7]$/i.test(key)) return
      const ed = active()
      const pitch = read()!.pitches.fromKey(key)
      if (pitch && !chord) return writePitch(pitch)
      const step = /^[1-7]$/.test(key)
        ? +key
        : key.toUpperCase() as Step
      ed.letter(step, chord)
    },
    writeRest() {
      if (enabled() && state.symbols) insert(active(), state.duration + 'Rest')
      else if (enabled() && !state.chording) active().write(null)
    },
    writeRhythm() {
      if (enabled() && state.symbols) insert(active(), 'cross')
      else if (enabled() && !state.chording) active().write('rhythm')
    },
    setAccidental(value: number, force = false) {
      const ed = active()
      const pitch = ed.note?.pitches.find(p => p.id === ed.state.tone) ?? ed.note?.pitches.at(-1)
      if (!pitch || !Number.isInteger(value) || Math.abs(value) > 2) return false
      return !!ed.replacePitch({ ...pitch, alter: value, natural: force && !value || undefined })
    },
    transposePitch(direction: 1 | -1, octave = false) {
      const ed = active()
      const pitch = ed.note?.pitches.find(p => p.id === ed.state.tone) ?? ed.note?.pitches.at(-1)
      if (pitch && canWritePitch()) ed.replacePitch(octave
        ? { ...pitch, octave: pitch.octave + direction } : semitone(pitch, direction))
    },
    shiftOctave(direction: 1 | -1) {
      if (!canWritePitch() || state.firstPitch + direction * 7 < 0 || state.firstPitch + direction * 7 > 56) return
      read()!.pitches.shift.value += direction
    },
    setInputAccidental(value: number | null) {
      if (canWritePitch() && (value === null || [-1, 0, 1].includes(value))) read()!.pitches.alter.value = value
    },
    setDynamic(value?: Dynamic) {
      if (!enabled() || (value !== undefined && !dynamics.includes(value))) return false
      return state.symbols ? !!value && !!insert(active(), value) : !!active().edit({ dynamic: value })
    },
    setLyrics(lyrics: readonly string[]) { return !!active().edit({ lyrics: [...lyrics] }) },
    toggleSlur() { active().slur() },
    remove(mode?: SelectionDelete) {
      if (!canRemove()) return
      if (selectedBreak.value !== undefined) notation.setMeasureBreak(selectedBreak.value, 'auto')
      else if (state.symbols) erase(active(), 'before')
      else active().remove(mode ?? options.selectionDelete)
    },
    deleteTone(index: number) {
      const ed = active()
      const note = ed.note?.pitches[index]?.id
      return !!ed.note && !!note && ed.apply({ type: 'erase', mode: 'tone', events: [ed.note.id], note })
    },
    setNotehead(head: Notehead, tone?: number) {
      const ed = active()
      const { indices } = ed.selection
      const focus = ed.state.selected
      const pitches = ed.note?.pitches
      const pitch = pitches?.find(p => p.id === (tone ?? ed.state.tone)) ?? pitches?.at(-1)
      const targets = indices.length > 1 ? indices.flatMap(i => ed.score.notes[i].pitches) : pitch ? [pitch] : []
      const changes = targets.filter(p => p.head !== head).map(p => ({ type: 'setNotehead', note: p.id, head }))
      if (!changes.length || !ed.apply(changes)) return false
      if (indices.length > 1) ed.pick(indices, focus)
      return true
    },
    writeSymbol(name: string) { return !!insert(active(), name) },
    moveSymbol(position: number) { if (state.symbols) move(active(), position) },
    deleteSymbol(direction: 'before' | 'after') { erase(active(), direction) },
    setZoom(percent: number) { if (enabled() && Number.isFinite(percent) && percent > 0) read()!.zoom.value = percent },
    setWidth(pt: number) { if (enabled() && Number.isFinite(pt) && pt > 0) read()!.width.value = pt },
  }
}

export type EditorCommands = ReturnType<typeof createCommands>
export type NotaEditorState = EditorCommands['state']
