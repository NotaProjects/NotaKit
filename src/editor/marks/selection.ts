import type { NotaEditorInstance } from '../api'
import { labels } from './catalog'

const multiple = new Set(['beam', 'slur', 'phrase', 'glissando', 'tremolo'])
const structure = new Set(['group', 'staff', 'voice'])

// 乐句按声部顺序连续。跨谱表的音仍归属原声部。
export function rangeInfo(editor: NotaEditorInstance, choice: string) {
  const { count } = editor.state.selection
  const name = choice.slice(0, -1)
  if (!count) return { hint: '点选起音', ready: false }
  const capabilities = editor.state.capabilities
  const reason = name === 'grace' ? capabilities?.grace : name === 'afterGrace' ? capabilities?.afterGrace
    : name === 'staff' || name === 'voice' ? capabilities?.split
    : name === 'tuplet' ? capabilities?.tuplet : name === 'slur' ? capabilities?.link : undefined
  if (reason) return { hint: reason, ready: false }
  if (!editor.state.selection.contiguous) return { hint: '请连续选择一段音符', ready: false }
  if (count === 1 && multiple.has(name)) return { hint: '点选结束音', ready: false }
  if (count > 1 && !structure.has(name) && !editor.state.sameLane) {
    return { hint: '请在同一声部选音', ready: false }
  }
  const hint = count === 1 ? '已选 1 音，可点结束音' : '已选 ' + count + ' 音'
  return { hint: labels[choice] + ' · ' + hint, ready: true }
}
