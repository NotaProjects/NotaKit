import type { Editor } from '../../core/edit'
import { allDurations, type Duration } from '../../core/score'

export function move(editor: Editor, position: number) {
  const symbolCursor = Math.max(0, Math.min(position, editor.score.notation.tail.length))
  editor.state = { ...editor.state, symbolCursor }
}

export function insert(editor: Editor, name: string) {
  const at = editor.state.symbolCursor
  if (at === undefined) return
  if (!editor.apply({ type: 'spliceSymbols', at, remove: 0, insert: [name] })) return
  const duration = name.replace(/(Note|Rest)$/, '') as Duration
  if (allDurations.includes(duration)) editor.rhythm(duration)
  return true
}

export function erase(editor: Editor, direction: 'before' | 'after') {
  const pos = editor.state.symbolCursor
  if (pos === undefined) return
  const length = editor.score.notation.tail.length
  const at = direction === 'before' ? pos - 1 : pos
  if (at < 0 || at >= length) return
  editor.apply({ type: 'spliceSymbols', at, remove: 1, insert: [] })
}
