import { shallowReactive, shallowRef } from 'vue'
import type { NotaEditorInstance } from '../../api'

// 同一编辑器可以接多组控件。由打开面板的控件承载，来自谱面的请求优先交给工具栏。
function createGroup() {
  return {
    key: Symbol(),
    owner: shallowRef<symbol>(),
    toolbars: shallowReactive<symbol[]>([]), keyboards: shallowReactive<symbol[]>([]),
  }
}
const groups = new WeakMap<NotaEditorInstance, ReturnType<typeof createGroup>>()
export function hostGroup(editor: NotaEditorInstance) {
  let group = groups.get(editor)
  if (!group) {
    group = createGroup()
    groups.set(editor, group)
  }
  return group
}
