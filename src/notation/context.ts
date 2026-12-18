import type { Score } from '../core/score'
import type { Editor } from '../core/edit'

export function contextAt(s: Score, index: number, measure?: number, voice?: number, after = false) {
  const { bars, items, parts, voices } = s.timeline
  const c = s.snapshot.contexts
  const event = measure === undefined ? items[index] : undefined
  const bar = event ? bars[event.bar] : bars.find(b => b.id === measure) ?? bars[0]
  const signatures = bar ? c.bars[bar.id] : c.header
  const lane = Array.from(voices).find(([, id]) => id === voice)?.[0]
  const staff = event?.staffId ?? parts.find(p => lane && p.lanes.includes(lane))?.id ?? parts[0]?.id
  const id = event?.note.id
  const change = id === undefined ? signatures.clefs[staff]
    : (after ? c.after[id] : undefined) ?? c.active[id]
  const reference = id === undefined ? signatures.references[voice ?? voices.values().next().value!] : c.references[id]
  return {
    key: bar?.key ?? s.notation.header.key ?? 'C',
    fifths: signatures.fifths,
    top: change ? c.change_tops[change] : c.tops[staff],
    reference,
  }
}

export function inputContext(editor: Editor, chord = false) {
  const { score, cursor, note, state } = editor
  const voice = state.voice ?? (state.lane ? score.timeline.voices.get(state.lane) : undefined)
  const i = cursor - 1
  const index = !note && voice && score.timeline.items[i]?.voice !== voice ? -1 : i
  return contextAt(score, index, note ? undefined : state.measure, voice,
    !chord && !state.chording && (!note || state.entering) && note?.kind !== 'blankBar')
}
