import { computed, inject, nextTick, onScopeDispose, provide, reactive, ref, shallowRef, watch, type InjectionKey } from 'vue'
import { useNotaEditor, useNotaPanels, type MeasureBreak, type NotaView, type PageArrangement, type ToolRequest, type PanelLayout, type NotaEditorInstance } from '@notakit/vue'
import { useScoreFile } from './scoreFile'
import { usePlayback } from './playback'
import { example } from '../services/example'

const key: InjectionKey<ReturnType<typeof createWorkspace>> = Symbol('studio')
const preferences = 'notakit.studio.workspace'
type Side = 'left' | 'right'
type Bottom = 'keyboard' | 'lyrics' | 'order' | 'playback'
export const modes = { staff: '五线谱', jianpu: '简谱', mixed: '简五对照', single: '单线谱' }
export const arrangements = { horizontal: '横向排列', vertical: '纵向排列', spread: '双页并排' } satisfies Record<PageArrangement, string>
export const previews = { ...arrangements, continuous: '连续视图', last: '沿用上次视图' }

export function createWorkspace(onSymbolContextMenu: (name: string, event: MouseEvent) => void, onContextMenu: (x: number, y: number) => void) {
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
  // 窄屏使用单个临时侧栏，不覆盖用户在桌面保存的布局。
  const smallScreen = matchMedia('(max-width:720px)')
  const narrow = ref(smallScreen.matches)
  const side = ref<Side>()
  function adapt() {
    narrow.value = smallScreen.matches
    side.value = target.value || section.value ? 'right' : library.value ? 'left' : undefined
  }
  smallScreen.addEventListener('change', adapt)
  onScopeDispose(() => smallScreen.removeEventListener('change', adapt))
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
    continuousEntry: true,
    onEditText(hit) {
      finishPopup()
      headerDraft.value = editor.getHeader()[hit.field] ?? ''
      popup.value = { kind: 'title', ...hit }
    },
    onSymbolContextMenu,
    onNoteContextMenu(index, x, y) {
      if (!state.selection.indices.includes(index)) editor.select(index)
      onContextMenu(x, y)
    },
    panelLayout: { position: { x: settings.left ? settings.leftWidth + 16 : 12, y: 104 }, ...settings.panel },
    onPanelLayoutChange: layout => { settings.panel = layout },
  })
  const { state } = editor
  const panels = useNotaPanels(editor)
  const target = shallowRef<ToolRequest>()
  type SettingsSection = 'overview' | 'display' | 'header' | 'fonts'
  const section = ref<SettingsSection>()
  const previewEditor = shallowRef<NotaEditorInstance>()
  const cancelPreview = shallowRef<() => void>()
  const popup = shallowRef<{
    anchor?: DOMRect
    signature?: ToolRequest
    field?: keyof ReturnType<NotaEditorInstance['getHeader']>
    label?: string
    insertAfter?: number
    kind: 'signature' | 'insert' | 'jump' | 'title' | 'entry'
  }>()
  const headerDraft = ref('')
  // 点击另一处谱头或保存时先提交当前字段。Esc 直接关闭浮窗，不写入草稿。
  function finishPopup() {
    const field = popup.value?.field
    if (field) {
      const value = headerDraft.value.trim()
      if (value !== (editor.getHeader()[field] ?? '')) editor.setHeader({ [field]: value || null })
    }
    popup.value = undefined
  }
  watch(() => state.pendingEntry, entry => {
    if (entry) popup.value = { kind: 'entry', anchor: anchor() }
    else if (popup.value?.kind === 'entry') popup.value = undefined
  }, { flush: 'sync' })
  const library = ref<{ group: string }>()
  const inspector = ref<'bar' | 'selection'>('selection')
  const bar = computed(() => state.position?.bar)
  const voices = computed(() => editor.ready ? editor.getStructure(bar.value ?? 0) : [])
  const voice = computed(() => voices.value.find(row => row.lane === (state.lane || state.position?.lane || state.currentLane)))
  const tone = computed(() => state.note?.pitches.find(p => p.id === state.tone) ?? state.note?.pitches.at(-1))
  const scoreFile = useScoreFile(editor, notify)
  const playback = usePlayback(editor, notify)
  watch(voices, rows => {
    const ids = new Set(rows.map(row => row.voice))
    playback.sounds.sync(rows)
    for (const id of playback.mix.keys()) if (!ids.has(id)) playback.mix.delete(id)
  })
  const { title } = scoreFile
  watch([scoreFile.generation, () => settings.defaultPreview], () => {
    const mode = settings.defaultPreview
    if (!scoreFile.opened.value || mode === 'last') return
    settings.continuous = mode === 'continuous'
    if (mode !== 'continuous') settings.arrangement = mode
  })
  watch(scoreFile.generation, () => {
    side.value = undefined
    library.value = undefined
    playback.reset()
    if (scoreFile.opened.value) playback.sounds.sync(voices.value)
    panels.closeAll()
    popup.value = undefined
    section.value = undefined
    target.value = undefined
    bottom.value = undefined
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
    section.value = undefined
    inspector.value = which
    if (narrow.value && side.value === 'right' && which === 'selection') side.value = undefined
  }
  watch([() => state.selected, () => state.tone, () => state.measure, () => state.selectedBreak, () => state.selection.indices.join(',')],
    () => {
      if (section.value || panels.picking || target.value?.kind === 'voices') return
      inspect('selection')
    }, { flush: 'sync' })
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
  const rightVisible = computed(() => !focusMode.value && (narrow.value ? side.value === 'right' : settings.right || !!section.value || !!target.value))
  const leftVisible = computed(() => !focusMode.value && (narrow.value ? side.value === 'left' : settings.left || !!library.value))
  function openSide(panel?: Side) {
    if (!narrow.value) return
    if (panel !== 'right') inspect('selection')
    if (panel !== 'left') library.value = undefined
    if (panel) bottom.value = undefined
    side.value = panel
  }
  function openSettings(which: SettingsSection = 'display') {
    focusMode.value = false
    popup.value = undefined
    target.value = undefined
    openSide('right')
    section.value = which
  }
  function showLibrary(group = '') {
    focusMode.value = false
    openSide('left')
    library.value = { group }
  }
  function floatPalette(group = '全部符号') {
    panels.open({ kind: 'marks', category: group === '全部符号' ? undefined : group, singleCategory: group !== '全部符号' })
  }
  function displayAccidental(kind: 'accidental' | 'courtesy') {
    const pitch = tone.value
    if (!pitch || state.selection.count !== 1) return notify('请先选择一个音高')
    const display = kind === 'accidental' ? 'Force' : 'Courtesy'
    run(() => editor.setAccidentalDisplay(pitch.id!, pitch.accidental === display ? 'Auto' : display))
  }
  function anchor() {
    const el = document.querySelector('.desk .score-canvas')
    const rect = el?.getBoundingClientRect()
    if (!el || !rect) return
    // 简五对照的同一个音有上下两处墨迹。面板要同时避开两处。
    const selected = Array.from(el.querySelectorAll<SVGRectElement>('rect.selected'))
    const first = selected.find(node => {
      const r = node.getBoundingClientRect()
      return r.bottom > rect.top && r.top < rect.bottom && r.right > rect.left && r.left < rect.right
    })
    if (!first) return
    const bounds = first.getBoundingClientRect()
    for (const node of selected) {
      if (node.dataset.note !== first.dataset.note || node.dataset.measure !== first.dataset.measure) continue
      const r = node.getBoundingClientRect()
      const top = Math.min(r.top, bounds.top)
      bounds.height = Math.max(r.bottom, bounds.bottom) - top
      bounds.y = top
    }
    return bounds
  }
  function tool(kind: ToolRequest['kind']) { request({ kind, singleCategory: kind !== 'marks' }) }
  function request(req: ToolRequest, origin?: DOMRect) {
    const { kind } = req
    if (kind === 'lyrics') return dock('lyrics')
    if (kind === 'display') return openSettings(req.settingsSection === 'header' || req.settingsSection === 'fonts' ? req.settingsSection : 'display')
    if (kind === 'key' || kind === 'time' || kind === 'clef') {
      const signature = kind === 'clef' && req.bar !== undefined && req.staff == null
        ? { ...req, staff: voice.value?.names.staff } : req
      popup.value = { kind: 'signature', signature, anchor: origin ?? anchor() }
      return
    }
    if (kind === 'marks' && !req.markName) return showLibrary(req.category)
    if (kind === 'help') return
    focusMode.value = false
    inspect('selection')
    openSide('right')
    target.value = req
  }
  function focusLyrics(verse?: number) {
    nextTick(() => {
      const inputs = document.querySelectorAll<HTMLInputElement>('.dock .syllables input')
      const input = (verse && inputs[verse - 1]) || Array.from(inputs).find(el => !el.tabIndex) || inputs[0]
      input?.focus({ preventScroll: true })
      input?.select()
      view.value?.revealSelection()
    })
  }
  watch(() => state.selected, () => {
    if (bottom.value === 'lyrics' && !focusMode.value && editor.focused && !(document.activeElement instanceof HTMLInputElement) && !state.entering) focusLyrics()
  }, { flush: 'post' })
  function run(action: () => unknown) {
    try {
      if (action() === false && state.notice) notify(state.notice)
      nextTick(editor.focus)
    } catch (error) { notify((error as Error).message); nextTick(editor.focus) }
  }
  type Clip = ReturnType<typeof editor.copyMusic>
  const clipboard = shallowRef<Clip>()
  watch(scoreFile.generation, () => { clipboard.value = undefined })
  const explicitBar = computed(() => inspector.value === 'bar' && !state.lane && state.selection.count <= 1 ? bar.value : undefined)
  const whole = computed(() => editor.ready && editor.selectedMeasures() || undefined)
  const selectedBars = computed(() => whole.value ? whole.value.last - whole.value.first + 1 : explicitBar.value !== undefined ? 1 : 0)
  function paste(clip = clipboard.value, after?: number) {
    if (!clip) return
    run(() => {
      const result = editor.pasteMusic(clip, after)
      if (result) {
        message.value = ''
        if (state.entering) editor.setEntering(false)
        inspect(clip.kind === 'measures' && clip.measures.length === 1 ? 'bar' : 'selection')
        nextTick(() => view.value?.revealSelection())
      }
      return result
    })
  }
  async function cut() {
    try {
      const generation = scoreFile.generation.value
      const changed = await editor.cutMusic(async clip => {
        if (!navigator.clipboard?.writeText) throw Error('无法写入系统剪贴板，未删除原内容')
        await navigator.clipboard.writeText(JSON.stringify(clip))
        if (generation !== scoreFile.generation.value) throw Error('乐谱已切换，未删除原内容')
        clipboard.value = clip
      }, explicitBar.value)
      if (changed) notify('已剪切，可在本谱内粘贴')
    } catch (error) { notify((error as Error).message) }
    editor.focus()
  }
  function copy(duplicate = false, index?: number) {
    try {
      const clip = editor.copyMusic(index ?? explicitBar.value)
      if (duplicate) paste(clip, index)
      else {
        clipboard.value = clip
        notify('已复制 ' + (clip.kind === 'measures' ? clip.measures.length + ' 个小节' : clip.nodes.length + ' 个音') + '，可在本谱内粘贴')
        editor.focus()
      }
    } catch (e) {
      if (!duplicate) clipboard.value = undefined
      notify((e as Error).message)
      editor.focus()
    }
  }
  function jump(index: number) {
    if (index < 0 || index >= state.barCount) return
    editor.selectMeasure(index)
    inspect('bar')
    nextTick(() => { editor.focus(); view.value?.revealSelection() })
  }
  function toggle(panel: Side) {
    if (narrow.value) {
      openSide(side.value === panel ? undefined : panel)
      editor.focus()
      return
    }
    if (panel === 'right' && (section.value || target.value)) {
      inspect('selection')
      if (!settings.right) return
    }
    if (panel === 'left' && library.value) {
      library.value = undefined
      if (!settings.left) return
    }
    if (focusMode.value) {
      focusMode.value = false
      settings[panel] = true
    } else settings[panel] = !settings[panel]
    editor.focus()
  }
  function dock(panel: Bottom, verse?: number) {
    openSide()
    bottom.value = bottom.value === panel && panel !== 'lyrics' ? undefined : panel
    focusMode.value = false
    if (panel === 'lyrics') focusLyrics(verse)
    else editor.focus()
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
    const rect = document.querySelector('.desk')?.getBoundingClientRect()
    if (rect && view.value) void view.value.zoomAt(Math.max(40, Math.min(300, value)), rect.x + rect.width / 2, rect.y + rect.height / 2)
    editor.focus()
  }
  const workspace = { editor, state, view, focusMode, bottom, settings, title, scoreFile, playback, voices, voice, tone, bar,
    showBreaks, breakAfter, canBreak, setBreak,
    displayAccidental, clipboard, copy, cut, paste, selectedBars, section, popup, headerDraft, finishPopup, previewEditor, cancelPreview, anchor, side, narrow, openSide, rightVisible, leftVisible, library, openSettings, showLibrary, floatPalette,
    panels, inspector, target, inspect, request, run, tool, notify, message, jump, toggle, dock, zoom, showExample }
  provide(key, workspace)
  return workspace
}

export function useStudio() { return inject(key)! }
