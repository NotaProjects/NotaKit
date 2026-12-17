import { nextTick, ref, shallowReactive, shallowRef } from 'vue'
import { createKeyboardTools } from './toolbar/keyboardTools'
import { markGroups, openTool, type ToolPage, type ToolbarPage, type QuickPage } from './toolbar/toolPage'
import type { NotaEditorInstance } from '../useNotaEditor'

export type PanelMode = 'auto' | 'inline' | 'floating'
export type ToolRequest = Omit<ToolPage, 'kind'> & { kind: ToolPage['kind'] | ToolbarPage }

export function toolPage(request: ToolRequest): ToolPage {
  const kind = request.kind
  return Object.hasOwn(markGroups, kind) ? { ...request, ...openTool(kind as QuickPage) } : { ...request, kind: kind as ToolPage['kind'] }
}

function createPanels(editor: NotaEditorInstance) {
  const page = shallowRef<ToolPage>()
  const copyHosts = shallowReactive(new Set<() => void>())
  function trackCopies(dismiss: () => void) {
    copyHosts.add(dismiss)
    return () => copyHosts.delete(dismiss)
  }
  function closeAll() {
    page.value = undefined
    for (const dismiss of copyHosts) dismiss()
  }
  const tools = createKeyboardTools(() => editor.state.symbols, () => editor.keyboardTools)
  const generation = ref(0)
  const rangeUsers = ref(0)
  // 独立的范围面板和内置面板可同时存在，关闭一份只释放自身的选段请求。
  function pickRange() {
    rangeUsers.value++
    let active = true
    return () => {
      if (active) rangeUsers.value--
      active = false
    }
  }
  function open(request: ToolRequest) {
    generation.value++
    page.value = toolPage(request)
  }
  function close() {
    page.value = undefined
    nextTick(editor.focus)
  }
  function escape(event: KeyboardEvent) {
    if (!page.value || event.key !== 'Escape' || event.isComposing || event.defaultPrevented) return
    event.stopPropagation()
    event.preventDefault()
    close()
  }
  return { page, tools, open, close, closeAll, trackCopies, escape, generation, pickRange,
    get hasOpenPanels() { return !!page.value || copyHosts.size > 0 },
    get picking() { return rangeUsers.value > 0 } }
}

// 只协调选择共享面板的控件。每个独立面板自己的表单和导航由面板管理。
const panels = new WeakMap<NotaEditorInstance, ReturnType<typeof createPanels>>()
export function useNotaPanels(editor: NotaEditorInstance) {
  let state = panels.get(editor)
  if (!state) {
    state = createPanels(editor)
    panels.set(editor, state)
  }
  return state
}
