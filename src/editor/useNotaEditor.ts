import { computed, effectScope, markRaw, nextTick, onMounted, onScopeDispose, ref, shallowRef, watch } from 'vue'
import type { SelectionDelete } from '../core/edit'
import { encodeOptions, type NotaScore, type ScoreHeader, type LayoutOptions } from '../engine/input'
import { getEngine, loadEngine } from '../engine/host'
import { decodeLayout } from '../engine/layout'
import type { SourceError } from '../notation/reader'
import type { KeyboardTool } from './controls/toolbar/toolPage'
import { createCommands, type EditorCommands } from './commands/commands'
import { useNotaPanels } from './controls/panels'
import { createPitchKeys } from './keyboard/pitchKeys'
import { useSource, type EditorMode } from './useSource'
import { viewBindings, type ViewBinding, type ViewEditor, type ViewHost } from './view/viewHost'
import { attachView } from './view/attachView'
import type { EditorPlaybackEvent, PlaybackSession } from '../engine/performance'

export interface PanelLayout {
  position?: { x: number; y: number }
  marksSize?: { width: number; height: number }
}

export interface NotaEditorOptions {
  layoutOptions?: LayoutOptions
  panelLayout?: PanelLayout
  onPanelLayoutChange?: (layout: PanelLayout) => void
  /** 由宿主为符号按钮提供上下文菜单。 */
  onSymbolContextMenu?: (name: string, event: MouseEvent) => void
  /** 多声部重叠时，由宿主接管已经完成声部命中的上下文菜单。 */
  onNoteContextMenu?: (index: number, x: number, y: number) => void
  /** 在可编辑谱面上为署名提供原位编辑入口。 */
  onEditText?: (target: { field: keyof ScoreHeader; label: string; anchor: DOMRect }) => void
  source?: string
  /** 撤销后保留录入状态。true 时遇到下一小节已有内容由宿主确认，'overwrite' 按拍位直接覆盖。 */
  continuousEntry?: boolean | 'overwrite'
  /** 选音删除默认原位补休止。remove 连同时值移除，录入时始终回退。 */
  selectionDelete?: SelectionDelete
  pitchInput?: 'register' | 'nearby'
  mode?: EditorMode
  keyboardTools?: readonly KeyboardTool[]
  onSourceChange?: (source: string) => void
  onModeChange?: (mode: EditorMode) => void
  onSourceError?: (error: SourceError) => void
}

export interface NotaEditorInstance extends ViewEditor, EditorCommands, PlaybackSession {
  readonly onNoteContextMenu?: NotaEditorOptions['onNoteContextMenu']
  readonly onEditText?: NotaEditorOptions['onEditText']
  readonly onSymbolContextMenu?: NotaEditorOptions['onSymbolContextMenu']
  panelLayout: PanelLayout
  readonly keyboardTools?: readonly KeyboardTool[]
  readonly focused: boolean
  readonly ready: boolean
  readonly mode: EditorMode | undefined
  readonly canUndo: boolean
  readonly canRedo: boolean
  undo(): void
  redo(): void
  setMode(mode: EditorMode): void
  load(source: string): void
  getSource(): string
  getScore(): NotaScore
  getScoreJSON(): string
  replaceScore(score: NotaScore | string): void
  draft(): string
  restore(data: string): void
  editLyrics(verse?: number): void
  focus(): void
  dispose(): void
}

type EditorContext = ReturnType<typeof createContext>

function createContext(options: NotaEditorOptions, api: NotaEditorInstance) {
  const source = useSource(options, options.onSourceChange, e => options.onSourceError?.(e),
    mode => options.onModeChange?.(mode))
  const { editor, mode, numeric, error, forgetInactive } = source
  const pitches = createPitchKeys(editor, numeric, computed(() => options.pitchInput !== 'nearby'))
  const zoom = ref(100)
  const width = ref(480)
  const panels = useNotaPanels(api)
  const { page, close: closeTools, escape: escapeTools } = panels
  const hosts = new Map<ViewHost, () => void>()
  let active: ViewHost | undefined
  function focus() {
    const target = active ?? hosts.keys().next().value
    if (!error.value) target?.focus()
  }
  watch(() => editor.value.score.timeline.voices, voices => {
    const lane = editor.value.state.lane
    if (lane && (voices.size < 2 || !voices.has(lane))) editor.value.setLane('')
  })
  watch(error, invalid => {
    if (invalid) page.value = undefined
  })
  watch(mode, () => {
    const open = page.value
    if (open && (open.at !== undefined || open.bar !== undefined || !['key', 'time', 'clef', 'display'].includes(open.kind))) {
      page.value = undefined
    }
  })
  watch(() => editor.value.state.selected, index => {
    if (index >= 0 && page.value?.kind === 'barline') closeTools()
  })
  watch(() => options.source, () => {
    if (page.value?.at !== undefined && !editor.value.score.notes[page.value.at]) closeTools()
  })
  function replace(change: () => void) {
    const previous = error.value
    error.value = ''
    try {
      change()
      forgetInactive()
      page.value = undefined
    } catch (e) {
      error.value = previous
      throw e
    }
  }
  const context = {
    ...source, api, pitches, zoom, width, page, panels,
    editLyrics: (verse?: number) => (active ?? hosts.keys().next().value)?.editLyrics?.(verse),
    focus, closeTools, escapeTools, replace,
    focused: () => [...hosts.keys()].some(host => host.area.contains(document.activeElement)),
  }
  const binding: ViewBinding = {
    bindSource: source.bindSource,
    get revision() { return editor.value.score },
    get width() { return width.value },
    render(settings, positions) {
      const doc = editor.value
      if (doc.symbols && !doc.score.notation.tail.length) return
      return decodeLayout(getEngine().render_session(doc.session, encodeOptions(settings), positions))
    },
    attach(host) {
      const select = () => { active = host }
      host.area.addEventListener('focusin', select)
      const detach = attachView(host, context)
      function disconnect() {
        if (!hosts.delete(host)) return
        detach()
        host.area.removeEventListener('focusin', select)
        if (active === host) active = undefined
      }
      hosts.set(host, disconnect)
      return disconnect
    },
  }
  function detachAll() {
    for (const disconnect of hosts.values()) disconnect()
  }
  return { ...context, binding, detachAll }
}

export type InteractionContext = Omit<EditorContext, 'binding' | 'detachAll'>

/** 每次调用拥有一份会话，所有挂载的视图借用它。引擎和字体由页面共享。 */
export function useNotaEditor(options: NotaEditorOptions = {}): NotaEditorInstance {
  const scope = effectScope(true)
  const current = shallowRef<EditorContext>()
  const failed = ref(false)
  const playback = new Set<(event: EditorPlaybackEvent) => void>()
  function publish(event: EditorPlaybackEvent) {
    for (const listener of playback) {
      try { listener(event) } catch (e) { console.error('播放事件处理失败', e) }
    }
  }
  let unwatch: (() => void) | undefined
  function watchPlayback() {
    const off = watch(() => current.value?.editor.value, (doc, _, cleanup) => {
      if (!doc) return
      doc.onPreview = publish
      cleanup(() => { doc.onPreview = undefined })
    }, { immediate: true, flush: 'sync' })
    const revision = watch([() => current.value?.editor.value.score, () => current.value?.error.value],
      () => publish({ type: 'change' }), { flush: 'sync' })
    return () => { off(); revision() }
  }
  let loading = false
  async function start() {
    if (!scope.active || loading || current.value) return
    loading = true
    failed.value = false
    try {
      await loadEngine()
      if (scope.active) current.value = scope.run(() => createContext(options, api))
    } catch (e) {
      console.error('制谱引擎加载失败', e)
      failed.value = true
    } finally {
      loading = false
    }
  }
  function dispose() {
    if (!scope.active) return
    publish({ type: 'dispose' })
    playback.clear()
    unwatch?.()
    current.value?.detachAll()
    current.value = undefined
    scope.stop()
  }
  onMounted(start)
  onScopeDispose(dispose)
  function active() {
    if (!current.value) throw Error('请等待制谱引擎就绪')
    return current.value
  }
  const layout = shallowRef<PanelLayout>(options.panelLayout ?? {})
  const commands = scope.run(() => {
    watch(() => options.panelLayout, value => { layout.value = value ?? {} })
    return createCommands(() => current.value, options)
  })!
  const core = {
    get panelLayout() { return layout.value },
    set panelLayout(value: PanelLayout) {
      layout.value = value
      options.onPanelLayoutChange?.(value)
    },
    get layoutOptions() { return options.layoutOptions },
    get keyboardTools() { return options.keyboardTools },
    get onNoteContextMenu() { return options.onNoteContextMenu },
    get onEditText() { return options.onEditText },
    get onSymbolContextMenu() { return options.onSymbolContextMenu },
    get focused() { return current.value?.focused() ?? false },
    get ready() { return !!current.value },
    get failed() { return failed.value },
    get error() { return current.value?.error.value ?? '' },
    get mode() { return current.value?.mode.value },
    get canUndo() { return !current.value?.error.value && !!current.value?.editor.value.canUndo },
    get canRedo() { return !current.value?.error.value && !!current.value?.editor.value.canRedo },
    undo() { if (api.canUndo) active().editor.value.undo() },
    redo() { if (api.canRedo) active().editor.value.redo() },
    setMode(mode: EditorMode) { active().setMode(mode) },
    load(source: string) {
      const ctx = active()
      ctx.page.value = undefined
      ctx.load(source)
      nextTick(ctx.focus)
    },
    getSource: () => active().editor.value.session.source(),
    getPlaybackTimeline() {
      const ctx = active()
      if (ctx.error.value) throw Error(ctx.error.value)
      return JSON.parse(ctx.editor.value.session.playback())
    },
    getPlaybackTarget() {
      const doc = active().editor.value
      if (doc.note) return { event: doc.note.id }
      const bar = doc.score.timeline.bars.findIndex(b => b.id === doc.state.measure)
      return bar >= 0 ? { bar: bar + 1 } : undefined
    },
    onPlayback(listener) {
      if (!scope.active) throw Error('编辑器已释放')
      playback.add(listener)
      unwatch ??= scope.run(watchPlayback)
      return () => {
        playback.delete(listener)
        if (!playback.size) {
          unwatch?.()
          unwatch = undefined
        }
      }
    },
    getScore: () => active().getScore(),
    getScoreJSON: () => active().editor.value.session.score(),
    replaceScore(score: NotaScore | string) {
      const ctx = active()
      ctx.replace(() => ctx.editor.value.replaceScore(typeof score === 'string' ? score : JSON.stringify(score)))
    },
    draft: () => active().editor.value.session.draft(),
    restore(data: string) {
      const ctx = active()
      ctx.replace(() => ctx.editor.value.restore(data))
    },
    editLyrics: (verse?: number) => current.value?.editLyrics(verse),
    focus: () => current.value?.focus(),
    retry: start,
    dispose,
  } satisfies Omit<NotaEditorInstance, keyof EditorCommands>
  const api = markRaw(Object.defineProperties(commands, Object.getOwnPropertyDescriptors(core)) as NotaEditorInstance)
  viewBindings.set(api, () => current.value?.binding)
  return api
}
