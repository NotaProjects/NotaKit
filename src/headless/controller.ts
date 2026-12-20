import { Editor, type SelectionDelete } from '../core/edit'
import type { Duration, Pitch, Step } from '../core/score'
import type { NotaScore } from '../engine/input'
import type { PlaybackTimeline } from '../engine/performance'
import { createNotationCommands } from './commands/notationCommands'

export type { Duration, Pitch, Step, NotaScore, PlaybackTimeline, SelectionDelete }
export { SourceError } from '../notation/reader'

export interface EditorOptions {
  /** 开启后，每次提交都必须能无损写回 NotaScript。 */
  textOnly?: boolean
  continuousEntry?: boolean | 'overwrite'
}

/** 与 Vue 共享编辑会话与命令，宿主自行决定输入方式和视图。 */
export function openEditor(input: string | NotaScore, options: EditorOptions = {}) {
  const structured = typeof input !== 'string'
  const doc = new Editor(structured ? '[nota]' : input, options.textOnly ?? !structured, options.continuousEntry)
  if (structured) {
    try {
      doc.replaceScore(JSON.stringify(input))
    } catch (error) {
      doc.dispose()
      throw error
    }
  }
  const active = () => {
    // 已释放的实例不能再从旧快照读写。
    void doc.session
    return doc
  }
  return {
    ...createNotationCommands(active, active),
    get capabilities() {
      const ed = active()
      return ed.symbols ? undefined : structuredClone(ed.capabilities)
    },
    get notice() { return active().notice },
    get canUndo() { return active().canUndo },
    get canRedo() { return active().canRedo },
    get selection() { return active().selection.indices.slice() },
    get pendingEntry() {
      const pending = active().pending
      return pending && { event: pending.target.id, reason: pending.reason, boundary: pending.boundary }
    },
    select(index: number, extend = false, tone?: number) {
      const ed = active()
      if (!Number.isInteger(index) || index < -1 || index >= ed.score.notes.length)
        throw RangeError('音符位置越界')
      if (tone !== undefined && !ed.score.notes[index]?.pitches.some(p => p.id === tone))
        throw RangeError('该音符不包含指定音高')
      ed.select(index, extend, tone)
    },
    setEntry(entering: boolean) { active().input(entering, false) },
    resolveEntry(action: 'insert' | 'replace' | 'cancel') { return active().resolveEntry(action) },
    setDuration(duration: Duration, dotted = false) { return active().rhythm(duration, dotted) },
    writePitch(pitch: Pitch) { active().write(pitch) },
    writeLetter(step: Step, chord = false) { active().letter(step, chord) },
    writeDegree(degree: number, chord = false) { active().letter(degree, chord) },
    writeRest() { active().write(null) },
    writeRhythm() { active().write('rhythm') },
    remove(mode?: SelectionDelete) { active().remove(mode) },
    undo() { active().undo() },
    redo() { active().redo() },
    getSource() { return active().session.source() },
    getScoreJSON() { return active().session.score() },
    getScore(): NotaScore { return JSON.parse(active().session.score()) },
    getPlaybackTimeline(): PlaybackTimeline { return JSON.parse(active().session.playback()) },
    load(source: string) { active().receive(source) },
    replaceScore(score: NotaScore | string) {
      active().replaceScore(typeof score === 'string' ? score : JSON.stringify(score))
    },
    draft() { return active().session.draft() },
    restore(data: string) { active().restore(data) },
    dispose() { doc.dispose() },
  }
}
export type HeadlessEditor = ReturnType<typeof openEditor>
