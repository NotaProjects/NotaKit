import { computed, inject, nextTick, onScopeDispose, provide, reactive, ref, shallowRef, watch, type InjectionKey } from 'vue'
import { useNotaEditor, useNotaPanels, type MeasureBreak, type NotaView, type PageArrangement, type ToolRequest, type PanelLayout } from '@notakit/vue'
import { useScoreFile } from './scoreFile'
import { usePlayback } from './playback'
import { example } from '../services/example'

const key: InjectionKey<ReturnType<typeof createWorkspace>> = Symbol('studio')
const preferences = 'notakit.studio.workspace'
type Side = 'left' | 'right'
type Bottom = 'keyboard' | 'lyrics' | 'order' | 'playback'
export const modes = { mixed: '简五对照', staff: '五线谱', jianpu: '简谱', single: '单线谱' }
export const arrangements = { horizontal: '横向排列', vertical: '纵向排列', spread: '双页并排' } satisfies Record<PageArrangement, string>
export const previews = { ...arrangements, continuous: '连续视图', last: '沿用上次视图' }

export function createWorkspace(onSymbolContextMenu: (name: string, event: MouseEvent) => void,
  openSettings: (section: ToolRequest['settingsSection']) => void) {
  const settings = reactive({
    left: innerWidth >= 900, right: innerWidth >= 720, leftWidth: 216, rightWidth: 276,
    continuous: false, arrangement: 'horizontal' as PageArrangement, defaultPreview: 'last' as keyof typeof previews, showBreaks: true,
    recent: [] as string[], panel: {} as PanelLayout, zoom: 100,
    favorites: ['fermata','trill','tuplet','slur*','|:',':|','segno','coda'],
  })
  try {
    const saved = JSON.parse(localStorage.getItem(preferences) || '{}')
    if (typeof saved.arrangement === 'string' && Object.hasOwn(arrangements, saved.arrangement)) settings.arrangement = saved.arrangement
    if (typeof saved.defaultPreview === 'string' && Object.hasOwn(previews, saved.defaultPreview)) settings.defaultPreview = saved.defaultPreview
    for (const field of ['left', 'right', 'continuous', 'showBreaks'] as const) {
      if (typeof saved[field] === 'boolean') settings[field] = saved[field]
    }
    for (const field of ['leftWidth', 'rightWidth', 'zoom'] as const) {
      if (Number.isFinite(saved[field])) settings[field] = saved[field]
    }
    if (Array.isArray(saved.recent)) settings.recent = saved.recent.slice(0, 4)
    if (Array.isArray(saved.favorites)) settings.favorites = saved.favorites.filter((name: unknown) => typeof name === 'string')
    if (saved.panel) settings.panel = saved.panel
  } catch { /* 禁用存储时保持本次会话可用 */ }
  watch(settings, () => {
    try { localStorage.setItem(preferences, JSON.stringify(settings)) } catch { /* 仅记住本次布局 */ }
  })
  const view = shallowRef<InstanceType<typeof NotaView>>()
  const focusMode = ref(false)
  const bottom = ref<Bottom>()
  const message = ref('')
  let timer: number
  function notify(text: string) {
    message.value = text
    clearTimeout(timer)
    timer = window.setTimeout(() => { message.value = '' }, 4200)
  }
  onScopeDispose(() => clearTimeout(timer))
  const editor = useNotaEditor({
    onSymbolContextMenu,
    panelLayout: { position: { x: settings.left ? settings.leftWidth + 16 : 12, y: 104 }, ...settings.panel },
    onPanelLayoutChange: layout => { settings.panel = layout },
  })
  const { state } = editor
  const panels = useNotaPanels(editor)
  const target = shallowRef<ToolRequest>()
  const inspector = ref<'score' | 'bar' | 'selection'>('selection')
  const bar = computed(() => state.position?.bar)
  const voices = computed(() => editor.ready ? editor.getStructure(bar.value ?? 0) : [])
  const voice = computed(() => voices.value.find(row => row.lane === (state.lane || state.position?.lane || state.currentLane)))
  const tone = computed(() => state.note?.pitches.find(p => p.id === state.tone) ?? state.note?.pitches.at(-1))
  const scoreFile = useScoreFile(editor, notify)
  const playback = usePlayback(editor, notify)
  const { title } = scoreFile
  watch([scoreFile.generation, () => settings.defaultPreview], () => {
    const mode = settings.defaultPreview
    if (!scoreFile.opened.value || mode === 'last') return
    settings.continuous = mode === 'continuous'
    if (mode !== 'continuous') settings.arrangement = mode
  })
  watch(scoreFile.generation, () => {
    playback.reset()
    panels.closeAll()
    message.value = ''
    if (!scoreFile.opened.value) {
      focusMode.value = false
      bottom.value = undefined
      return
    }
    inspect('selection')
    nextTick(() => { view.value?.goToPage(1); editor.focus() })
  })
  watch([scoreFile.opened, title], ([opened, name]) => {
    document.title = opened ? name + ' · Nota Studio' : 'Nota Studio'
  }, { immediate: true })
  function inspect(which: typeof inspector.value) {
    target.value = undefined
    inspector.value = which
  }
  watch([() => state.selected, () => state.tone, () => state.measure, () => state.selectedBreak, () => state.selection.indices.join(',')],
    () => inspect('selection'), { flush: 'sync' })
  const showBreaks = computed(() => settings.showBreaks && !focusMode.value)
  watch(showBreaks, visible => {
    if (!visible && state.selectedBreak !== undefined) editor.select(-1)
  })
  const breakBar = computed(() => target.value?.kind === 'barline'
    ? target.value.before ? undefined : target.value.bar
    : state.lastSelectedBar ?? bar.value)
  const breakAfter = computed(() => breakBar.value === undefined ? undefined : editor.getMeasure(breakBar.value)?.breakAfter)
  const canBreak = computed(() => breakBar.value !== undefined && breakBar.value < state.barCount - 1)
  function setBreak(value: MeasureBreak) {
    const index = breakBar.value
    if (index === undefined || value === breakAfter.value) return
    const select = showBreaks.value && value !== 'auto' && !state.note && !state.entering
    run(() => {
      if (!editor.setMeasureBreak(index, value)) return false
      if (select) editor.selectBreak(index)
    })
  }
  function tool(kind: ToolRequest['kind']) {
    if (kind === 'key' || kind === 'time' || kind === 'clef' || kind === 'display') return openSettings(kind)
    panels.open({ kind, singleCategory: kind !== 'marks' })
  }
  function request(request: ToolRequest) {
    if (request.at == null && request.bar == null && !request.mark && !request.staff &&
      ['key', 'time', 'clef', 'display'].includes(request.kind)) return tool(request.kind)
    if (settings.right && !focusMode.value && ['annotation', 'metronome', 'finger', 'barline'].includes(request.kind)) {
      target.value = request
    } else panels.open(request)
  }
  function run(action: () => unknown) {
    try {
      if (action() === false && state.notice) notify(state.notice)
      nextTick(editor.focus)
    } catch (error) { notify((error as Error).message) }
  }
  function jump(index: number) {
    if (index < 0 || index >= state.barCount) return
    editor.selectMeasure(index)
    inspect('bar')
    nextTick(() => { editor.focus(); view.value?.revealSelection() })
  }
  function toggle(panel: Side) {
    if (focusMode.value) {
      focusMode.value = false
      settings[panel] = true
    } else settings[panel] = !settings[panel]
    editor.focus()
  }
  function dock(panel: Bottom) {
    bottom.value = bottom.value === panel ? undefined : panel
    focusMode.value = false
    editor.focus()
  }
  function showExample() {
    editor.load(example)
    editor.select(5)
    editor.select(5, false, state.note?.pitches[1]?.id)
    nextTick(editor.focus)
  }
  watch(() => editor.ready, ready => {
    if (ready) editor.setZoom(settings.zoom)
  })
  watch(() => state.zoom, zoom => { settings.zoom = zoom })
  function zoom(value: number) {
    editor.setZoom(Math.max(40, Math.min(300, value)))
    nextTick(() => { editor.focus(); view.value?.revealSelection() })
  }
  const workspace = { editor, state, view, focusMode, bottom, settings, title, scoreFile, playback, voices, voice, tone, bar,
    showBreaks, breakAfter, canBreak, setBreak,
    panels, inspector, target, inspect, request, run, tool, notify, message, jump, toggle, dock, zoom, showExample }
  provide(key, workspace)
  return workspace
}

export function useStudio() { return inject(key)! }
