import { allDurations, type NotaEditorInstance } from '../api'

export function keydown(event: KeyboardEvent, editor: NotaEditorInstance, numeric: boolean) {
  if (editor.state.symbols) return symbolKey(editor, event)
  if (event.isComposing || event.defaultPrevented || event.altKey) return
  const key = event.key.toLowerCase()
  const { entering, duration, dotted } = editor.state
  const pitch = editor.state.note?.pitches.find(p=>p.id===editor.state.tone) ?? editor.state.note?.pitches.at(-1)
  const modifier = event.metaKey || event.ctrlKey

  if (modifier && key === 'z') event.shiftKey ? editor.redo() : editor.undo()
  else if (modifier && key === 'y') editor.redo()
  else if (modifier && !event.shiftKey && (key === 'backspace' || key === 'delete')) editor.remove('remove')
  else if (editor.state.single && (key === 'arrowup' || key === 'arrowdown' || /^[a-g1-7]$/.test(key))) return
  else if (key === 'arrowup' || key === 'arrowdown') {
    if (!pitch) return
    const dir = key === 'arrowup' ? 1 : -1
    editor.transposePitch(dir, modifier || numeric)
  } else if (modifier) return
  else if (key === 'n') editor.setEntering(!entering)
  else if (key === 'i' || key === 'insert') editor.setEntering(true)
  else if (key === 'escape' && editor.state.chording) editor.setChordMode(false)
  else if (key === 'escape') entering ? editor.setEntering(false) : editor.select(-1)
  else if (key === 'arrowright') editor.moveSelection(1, event.shiftKey)
  else if (key === 'arrowleft') editor.moveSelection(-1, event.shiftKey)
  else if (key === 'backspace' || key === 'delete') editor.remove()
  else if (key === '.') editor.setDotted(!dotted)
  else if (key === '[' || key === ']' || key === '【' || key === '】') {
    const next = allDurations[allDurations.indexOf(duration) + ('[【'.includes(key) ? -1 : 1)]
    if (next) editor.setDuration(next, dotted)
  } else if (event.shiftKey && /^[a-g]$/.test(key)) {
    editor.writeKey(key, true)
  } else if ((entering || editor.state.chording || editor.state.note || editor.state.measure) && /^[a-g1-7]$/.test(key)) {
    if (editor.state.chording && event.repeat) return
    editor.writeKey(key)
  } else if ((entering || editor.state.note || editor.state.measure) && (key === '0' || key === 'x')) {
    key === 'x' ? editor.writeRhythm() : editor.writeRest()
  } else return
  event.preventDefault()
}

function symbolKey(editor: NotaEditorInstance, event: KeyboardEvent) {
  if (event.isComposing || event.defaultPrevented || event.altKey) return
  const key = event.key.toLowerCase()
  const pos = editor.state.symbolCursor ?? 0
  if (event.metaKey || event.ctrlKey) {
    if (key === 'z') event.shiftKey ? editor.redo() : editor.undo()
    else if (key === 'y') editor.redo()
    else return
  } else if (key === 'backspace') editor.deleteSymbol('before')
  else if (key === 'delete') editor.deleteSymbol('after')
  else if (key === 'arrowleft') editor.moveSymbol(pos - 1)
  else if (key === 'arrowright') editor.moveSymbol(pos + 1)
  else if (key === 'home') editor.moveSymbol(0)
  else if (key === 'end') editor.moveSymbol(editor.state.symbolCount)
  else if (key === '0') editor.writeSymbol(editor.state.duration + 'Rest')
  else if (key === '.') editor.writeSymbol('dot')
  else if (key === 'x') editor.writeSymbol('cross')
  else return
  event.preventDefault()
}
