<script setup lang="ts">
import { computed, nextTick, onMounted, onScopeDispose, ref, shallowRef, watch } from 'vue'
import { ArrowUpRight, ChevronLeft, ChevronRight, Download, FileMusic, FileText, Grip, Keyboard, ListMusic, Maximize, Minimize, Minus,
  PanelLeft, PanelRight, Plus, Printer, Eye, Volume2, VolumeX, X } from '@lucide/vue'
import { NotaKeyboard, NotaLyricsPanel, NotaPanelHost, NotaView, pitchName, shortcuts, type LayoutSize, type ToolRequest } from '@notakit/vue'
import { arrangements, createWorkspace, modes, previews } from './composables/workspace'
import { usePanelDrag } from './composables/panelDrag'
import { useScoreZoom } from './composables/scoreZoom'
import { useInstallation } from './composables/installation'
import Divider from './components/Divider.vue'
import Palette from './components/editing/Palette.vue'
import Inspector from './components/editing/Inspector.vue'
import Toolbar from './components/editing/Toolbar.vue'
import type { OpenFile } from './composables/scoreFile'
import { extensions } from './services/files'
import Transfer from './components/files/Transfer.vue'
import SoundLibrary from './components/playback/SoundLibrary.vue'
import PlaybackOptions from './components/playback/PlaybackOptions.vue'
import StudioHelp from './components/StudioHelp.vue'
import QuickEdit from './components/editing/QuickEdit.vue'
import ModePicker from './components/settings/ModePicker.vue'
import Welcome from './components/files/Welcome.vue'
import FileDrop from './components/files/FileDrop.vue'
import Examples from './components/files/Examples.vue'
import About from './components/About.vue'
import ConfirmDialog from './components/ConfirmDialog.vue'

const { editor, state, settings, panels, run, notify, message, request, tool, view, bottom, focusMode,
  showBreaks, breakAfter, canBreak, setBreak,
  cancelPreview, side, narrow, openSide, library, copy, cut, paste, clipboard, selectedBars, popup, finishPopup, section, previewEditor, leftVisible, rightVisible, target, openSettings, anchor, showLibrary,
  jump, zoom, toggle, dock, title, scoreFile, playback, voice, tone, bar, inspect } = createWorkspace(symbolMenu, (x, y) => showMenu('选区', x, y))
const { opened, filename, dirty, current, generation, busy, canWrite } = scoreFile
const { pending, answer } = scoreFile.confirmation
const { state: recovery, setEnabled: setRecovery } = scoreFile.recovery
const { prompt: installPrompt, install, offlineStatus, reminder, afterSave } = useInstallation(notify)
watch(generation, () => { reminder.value = false })
useScoreZoom(view, editor)
const input = ref<HTMLInputElement>()
const picked = shallowRef<OpenFile>()
const { cursor, follow, preview, preparing } = playback
const defaultHeader = { title: '未命名乐谱', lyricist: '', composer: '' }
const newHeader = ref({ ...defaultHeader })
const defaultMode = 'staff'
const newMode = ref<keyof typeof modes>(defaultMode)
const error = ref('')
const menu = ref('')
let trigger: HTMLElement | undefined
function stepMenu(e: KeyboardEvent) {
  if (!['ArrowUp','ArrowDown','ArrowLeft','ArrowRight','Home','End'].includes(e.key)) return
  e.preventDefault()
  const items = Array.from(document.querySelectorAll<HTMLButtonElement>('.menu-list button:enabled'))
  const direction = e.key === 'ArrowUp' || e.key === 'ArrowLeft' ? -1 : 1
  if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
    const nav = Array.from(document.querySelectorAll<HTMLButtonElement>('.top nav button'))
    if (!trigger) return
    const next = nav[(nav.indexOf(trigger as HTMLButtonElement) + direction + nav.length) % nav.length]
    next.click()
    return
  }
  const index = items.indexOf(document.activeElement as HTMLButtonElement)
  items[e.key === 'Home' ? 0 : e.key === 'End' ? items.length - 1 : (index + direction + items.length) % items.length]?.focus()
}
const symbol = ref('')
const favorite = computed(() => settings.favorites.includes(symbol.value))
const menuPosition = ref({ left: '', top: '' })
const dialog = ref<HTMLDialogElement>()
const modal = ref('')
const exporting = computed(() => modal.value === '导出乐谱' || modal.value === '导出音频')
const exportPanel = usePanelDrag(computed(() => exporting.value ? dialog.value : undefined))
const locator = ref<HTMLButtonElement>()
const scorePoint = shallowRef<DOMRect>()
const popupId = ref(0)
watch(popup, () => popupId.value++)
function scoreTool(req: ToolRequest) {
  request(req, scorePoint.value)
  scorePoint.value = undefined
}
function rememberTarget(event: Event) {
  const el = (event.target as Element).closest('.signature, .nk-barline')
  scorePoint.value = el?.getBoundingClientRect()
}
function locate() { popup.value = { kind: 'jump', anchor: locator.value?.getBoundingClientRect() } }
function insertBars() {
  popup.value = { kind: 'insert', insertAfter: state.lastSelectedBar ?? bar.value, anchor: anchor() }
}
function closeTool() {
  if (popup.value) popup.value = undefined
  else if (section.value || target.value) inspect('selection')
  else if (narrow.value && side.value) openSide()
  else if (bottom.value) bottom.value = undefined
  else if (library.value && !settings.left) library.value = undefined
  else return false
  nextTick(editor.focus)
  return true
}
const full = ref(false)
const canFullscreen = document.fullscreenEnabled
const overflow = ref('')
const print = ref(false)
const paper = computed(() => typeof state.print.paper === 'string' ? state.print.paper : state.print.paper ? '自定义' : '连续')
const continuous = computed(() => !print.value && settings.continuous)
const beat = computed(() => state.beat && '第 ' + state.beat.number + (state.beat.numerator ? ' + ' + state.beat.numerator + '/' + state.beat.denominator : '') + ' 拍')
const layout = (size: LayoutSize) => { overflow.value = size.overflowMessage ?? '' }
function open(name: string) {
  if (state.pendingEntry) editor.resolveEntry('cancel')
  cancelPreview.value?.()
  finishPopup()
  if (modal.value && modal.value !== name) dialog.value?.close()
  error.value = ''
  if (name === '新建乐谱') {
    newMode.value = defaultMode
    newHeader.value = { ...defaultHeader }
  }
  modal.value = name
  if (name === '保存乐谱') return
  nextTick(() => {
    if (['音源与混音', '新建乐谱', '工作台设置', '操作与快捷键', '关于 Nota Studio'].includes(name)) dialog.value?.showModal()
    else dialog.value?.show()
    if (name === '操作与快捷键') dialog.value?.querySelector('input')?.focus()
    if (name === '新建乐谱') dialog.value?.querySelector('input')?.select()
  })
}
function close() {
  dialog.value?.close()
  modal.value = ''
  picked.value = undefined
  editor.focus()
}
// 一个编辑会话只占一条历史记录。换谱不叠加记录，也不把文件或谱面放进历史。
function enterWorkspace() {
  if (!history.state?.notaStudioScore) history.pushState({ notaStudioScore: true }, '')
}
watch(opened, active => { if (active) enterWorkspace() })
function backToWelcome() {
  if (!opened.value || busy.value) return
  if (history.state?.notaStudioScore) history.back()
  else scoreFile.closeScore()
}
async function onBack() {
  if (!opened.value || history.state?.notaStudioScore) return
  if (pending.value) {
    answer(false)
  } else if (!busy.value) {
    menu.value = ''
    if (modal.value) close()
    if (popup.value?.kind === 'title') finishPopup()
    await scoreFile.closeScore()
  }
  // 浏览器此时已经退回欢迎页的记录。取消放弃修改时恢复返回入口。
  if (opened.value) enterWorkspace()
}
function showMenu(name: string, x: number, y: number, opener?: HTMLElement, keyboard = false) {
  trigger = opener
  menuPosition.value = { left: Math.max(0, Math.min(x, innerWidth-224)) + 'px', top: y + 'px' }
  menu.value = name
  nextTick(() => {
    const list = document.querySelector<HTMLElement>('.menu-list')
    if (list && !list.matches(':popover-open')) list.showPopover?.()
    if (keyboard) list?.querySelector<HTMLButtonElement>('button:enabled')?.focus({ preventScroll: true })
    if (list && list.offsetHeight + y > innerHeight) menuPosition.value.top = Math.max(2, innerHeight-list.offsetHeight-3) + 'px'
  })
}
function contextMenu(e: MouseEvent) {
  if (e.defaultPrevented) return
  e.preventDefault()
  const hit = (e.target as Element).closest<SVGElement>('[data-break-after], [data-bar], [data-measure], [data-note]')
  if (!hit) return showMenu('空白处', e.clientX, e.clientY)
  if (hit.dataset.breakAfter != null) editor.selectBreak(Number(hit.dataset.breakAfter))
  else if (hit.dataset.bar != null) jump(Number(hit.dataset.bar))
  else if (!editor.selectTarget(Number(hit.dataset.note), Number(hit.dataset.measure))) return
  showMenu('选区', e.clientX, e.clientY)
}
function symbolMenu(name: string, event: MouseEvent) {
  event.preventDefault()
  symbol.value = name
  showMenu('符号', event.clientX, event.clientY)
}
function toggleFavorite() {
  if (favorite.value) settings.favorites = settings.favorites.filter(name => name !== symbol.value)
  else settings.favorites.push(symbol.value)
  editor.focus()
}
function fromButton(name: string, e: MouseEvent) {
  if (menu.value === name) { menu.value = ''; return }
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()
  showMenu(name, rect.left, rect.bottom, e.currentTarget as HTMLElement, e.detail === 0 && e.type === 'click')
}
function outside(e: Event) {
  const el = e.target as Element
  if (state.pendingEntry && !el.closest('.quick-edit')) editor.resolveEntry('cancel')
  if (previewEditor.value && !el.closest('.score-preview, .quick-edit')) {
    // 预览里的事件沿用原谱 ID。在视图切回原谱之前记住用户真正点中的对象。
    const hit = el.closest<SVGElement>('.desk [data-note], .desk [data-measure]')
    cancelPreview.value?.()
    if (hit) editor.selectTarget(Number(hit.dataset.note), Number(hit.dataset.measure))
  }
  if (popup.value && !el.closest('.quick-edit')) finishPopup()
  if (!el.closest('.menu-list, [aria-haspopup="menu"]')) menu.value = ''
}
async function fullscreen() {
  try {
    if (document.fullscreenElement) await document.exitFullscreen()
    else await document.documentElement.requestFullscreen()
  } catch { notify('当前浏览器未允许全屏') }
  finally { if (opened.value) editor.focus() }
}
function printScore() {
  cancelPreview.value?.()
  panels.close()
  print.value = true
  nextTick(() => window.print())
}
function quickStart(mode: keyof typeof modes) {
  newHeader.value = { ...defaultHeader }
  newMode.value = mode
  newScore()
}
async function newScore() {
  try {
    const { title, lyricist, composer } = newHeader.value
    const header = { title: title.trim(), lyricist: lyricist.trim(), composer: composer.trim() }
    const unsaved = header.title !== defaultHeader.title || !!header.lyricist || !!header.composer
    // 谱头随新文档一起载入，第一次撤销只影响用户后续的编辑。
    const fields = Object.entries(header).filter(([, text]) => text).map(([key, text]) => key + '=' + JSON.stringify(text))
    const switched = await scoreFile.switchTo(() => {
      const options = ['view=' + newMode.value, 'time=4/4', 'key=C', 'paper=A4', ...fields]
      editor.load('[nota ' + options.join(',') + '] !empty |]')
      editor.setEntering(true)
    }, { unsaved })
    if (switched) close()
  } catch (e) {
    if (modal.value) error.value = (e as Error).message
    else notify((e as Error).message)
  }
}
function save(as = false) {
  if (busy.value) return
  open(as || !canWrite || !current.value?.handle ? '另存为' : '保存乐谱')
}
async function openFile(handle?: FileSystemFileHandle) {
  const source = handle ? await scoreFile.reopen(handle) : await scoreFile.pick(input.value!)
  if (source) loadFile(source)
}
function loadFile(source: OpenFile) {
  picked.value = source
  open('打开乐谱')
}
function readFile() {
  const file = input.value?.files?.[0]
  if (!file) return
  input.value!.value = ''
  loadFile({ file })
}
type MenuAction = (() => void) | string
type Item = [string, MenuAction, boolean?, string?]
function activateItem(action: MenuAction) {
  menu.value = ''
  if (opened.value) editor.focus()
  if (typeof action === 'string') window.open(action, '_blank', 'noopener,noreferrer')
  else action()
}
const breakItems = computed<Item[]>(() => [
  ['在本节后换行', () => setBreak('line'), !canBreak.value || breakAfter.value === 'line'],
  ['在本节后换页', () => setBreak('page'), !canBreak.value || !state.print.paper || breakAfter.value === 'page'],
  ...(!breakAfter.value || breakAfter.value === 'auto' ? [] : [
    [breakAfter.value === 'page' ? '删除分页' : '删除换行', () => setBreak('auto')] as Item,
  ]),
])
const startActions: Record<string, () => void> = {
  n: () => open('新建乐谱'), o: () => openFile(), i: () => open('导入乐谱'),
}
const startItems = computed<Item[]>(() => [
  ['新建乐谱…', startActions.n, busy.value, shortcuts.command('N')],
  ['打开乐谱…', startActions.o, busy.value, shortcuts.command('O')],
  ['导入乐谱…', startActions.i, busy.value, shortcuts.command('I')],
])
const preferences: Item = ['工作台设置…', () => open('工作台设置')]
const copyItems = computed<Item[]>(() => {
  const count = selectedBars.value || state.selection.count
  const label = selectedBars.value ? count + ' 个小节' : count + ' 个音'
  const singleBar = bar.value !== undefined && !selectedBars.value && state.selection.count <= 1
  return [
    ['剪切' + (count ? ' ' + label : ''), () => void cut(), !count, shortcuts.command('X')],
    ['复制' + (count ? ' ' + label : ''), () => copy(), !count, shortcuts.command('C')],
    ['粘贴到后面', () => paste(), !clipboard.value || bar.value === undefined, shortcuts.command('V')],
    ...(singleBar ? [[ '在后面复制第 ' + (bar.value! + 1) + ' 小节', () => copy(true, bar.value)] as Item] : []),
    ...(count && !singleBar ? [['在后面复制 ' + label, () => copy(true)] as Item] : []),
  ]
})
const menus = computed<Record<string, Item[]>>(() => ({
  文件: opened.value ? [
    ...startItems.value,
    ...scoreFile.recent.files.value.slice(0, 4).map((file): Item => ['最近打开 · ' + file.name, () => openFile(file), busy.value]),
    ['保存', () => save(), busy.value, shortcuts.command('S')],
    ['另存为…', () => save(true), busy.value, shortcuts.command('S', true)],
    ['导出乐谱…', () => open('导出乐谱')], ['打印…', printScore, false, shortcuts.command('P')],
    ['打开示例…', () => open('示例乐谱'), busy.value],
    ['关闭乐谱', backToWelcome, busy.value],
    preferences,
  ] : [...startItems.value, preferences],
  编辑: [
    ['撤销', () => run(editor.undo), !editor.canUndo, shortcuts.undo], ['重做', () => run(editor.redo), !editor.canRedo, shortcuts.redo],
    ...copyItems.value,
    ['清空第 ' + ((bar.value ?? 0) + 1) + ' 小节', () => run(() => editor.clearMeasure(bar.value)), !editor.getMeasure()?.count],
    ['删除选中内容', () => run(editor.remove), !editor.canRemove, 'Del'],
    ['选中所在小节', () => jump(bar.value!), bar.value === undefined], ['定位小节…', locate, !state.barCount, shortcuts.command('G')],
  ],
  视图: [
    ...(Object.keys(arrangements) as (keyof typeof arrangements)[]).map((key): Item => [
      (!settings.continuous && state.print.paper && settings.arrangement === key ? '✓ ' : '') + arrangements[key],
      () => { settings.continuous = false; settings.arrangement = key; editor.focus() }, !state.print.paper,
    ]),
    [settings.continuous ? '✓ 连续视图' : '连续视图', () => { settings.continuous = !settings.continuous }, !state.print.paper && !settings.continuous],
    [settings.showBreaks ? '✓ 换行与分页标记' : '换行与分页标记', () => { settings.showBreaks = !settings.showBreaks }],
    ['适合宽度', () => zoom(100)], ['符号库与结构', () => toggle('left')], ['属性检查器', () => toggle('right')],
    ['屏幕键盘', () => dock('keyboard')], ['演奏顺序', () => dock('order')],
    ['音源与混音…', () => open('音源与混音')],
    ['专注模式', toggleFocus, false, 'F9'],
    ...(document.fullscreenEnabled ? [[full.value ? '退出全屏' : '全屏', fullscreen] as Item] : []),
  ],
  乐谱: [
    ['谱首调号…', () => tool('key')], ['谱首拍号…', () => tool('time')], ['谱首谱号…', () => tool('clef')],
    ...(['key', 'time', 'clef'] as const).map((kind): Item => [
      (bar.value == null ? '选中小节后' : '从第 ' + (bar.value + 1) + ' 小节起') + { key:'转调', time:'变拍', clef:'换谱号' }[kind] + '…',
      () => request({ kind, bar: bar.value }), bar.value == null,
    ]),
    ['插入空小节…', insertBars], ['谱表与声部…', () => tool('voices')],
    ['速度与表情…', () => showLibrary('速度与表情')], ['连音组…', () => tool('tuplet')],
    ['和声…', () => showLibrary('和声')], ['歌词…', () => dock('lyrics')],
    ['反复与跳转…', () => showLibrary('反复与跳转')], ['全部符号…', () => showLibrary()],
  ],
  排版: [
    ['页面设置…', () => openSettings()], ['谱头…', () => openSettings('header')], ['字体…', () => openSettings('fonts')],
    ...breakItems.value,
  ],
  帮助: [
    ...(installPrompt.value ? [['安装 Nota Studio…', install] as Item] : []),
    ['操作与快捷键', () => open('操作与快捷键')],
    ['NotaKit 首页', '../'], ['Playground', '../playground/'],
    ['关于 Nota Studio', () => open('关于 Nota Studio')],
  ],
  符号: [[favorite.value ? '从常用移除' : '添加到常用', toggleFavorite]],
  空白处: [['适合宽度', () => zoom(100)], ['定位小节…', locate], ['页面设置…', () => openSettings()]],
  选区: state.selectedBreak !== undefined ? breakItems.value.filter(([, , disabled]) => !disabled) : [
    ...(state.lanes.length > 1 && (state.lane || state.currentLane) ? [
      [state.lane ? '解除锁定' : '锁定此声部', () => run(() => editor.setLane(state.lane ? '' : state.currentLane!))] as Item,
    ] : []),
    ['查看属性', () => { focusMode.value = false; inspect('selection'); if (narrow.value) openSide('right'); else settings.right = true }],
    ['选中所在小节', () => jump(bar.value!), bar.value === undefined], ['添加符号…', () => showLibrary()],
    ...copyItems.value,
    ...breakItems.value,
    ['清空第 ' + ((bar.value ?? 0) + 1) + ' 小节', () => run(() => editor.clearMeasure(bar.value)), !editor.getMeasure()?.count],
    ['删除选中内容', () => run(editor.remove), !editor.canRemove],
  ],
}))
function toggleFocus() {
  focusMode.value = !focusMode.value
  menu.value = ''
  cancelPreview.value?.()
  finishPopup()
  panels.closeAll()
  nextTick(editor.focus)
}
function focusKeys(e: KeyboardEvent) {
  if (pending.value || e.defaultPrevented || e.isComposing || e.keyCode === 229) return
  const el = e.target as Element
  if (el.closest('.modal.confirm')) return
  if (popup.value?.kind === 'signature' && e.key !== 'Escape' && e.key !== 'Tab' && !el.closest('.quick-edit') && !e.ctrlKey && !e.metaKey) {
    e.preventDefault()
    e.stopPropagation()
    return
  }
  if (state.pendingEntry && !['Escape', 'Tab'].includes(e.key) && !e.metaKey && !e.ctrlKey &&
      !(el.closest('.quick-edit .panel-handle') && e.key.startsWith('Arrow')) &&
      !(el.closest('.quick-edit button') && ['Enter', ' '].includes(e.key))) {
    e.preventDefault()
    e.stopPropagation()
    return
  }
  if (e.key === 'Escape') {
    if (document.querySelector('.volumes:popover-open')) return
    if (menu.value) {
      menu.value = ''
      e.preventDefault()
      e.stopPropagation()
      if (trigger?.isConnected) trigger.focus()
      else editor.focus()
      return
    }
    else if (state.pendingEntry) editor.resolveEntry('cancel')
    else if (popup.value) closeTool()
    else if (modal.value) close()
    else if (el.closest('.search, .score-preview, .header-settings input')) return
    else if (focusMode.value && !popup.value && !state.entering) toggleFocus()
    else if (focusMode.value && !popup.value) return
    else if (!closeTool()) return
    e.preventDefault()
    e.stopPropagation()
    nextTick(editor.focus)
    return
  }
  if (opened.value && e.key === 'F9' && !modal.value && !state.pendingEntry) {
    e.preventDefault()
    toggleFocus()
  }
}
function keys(e: KeyboardEvent) {
  if (pending.value || e.defaultPrevented || e.isComposing || e.keyCode === 229) return
  if (modal.value && (!exporting.value || (e.target as Element).closest('.modal'))) return
  const key = e.key.toLowerCase()
  const modifier = e.ctrlKey || e.metaKey
  const typing = (e.target as Element).closest('input, textarea, select, [contenteditable]')
  const start = !typing && !e.altKey && !e.shiftKey && (modifier || !opened.value) && startActions[key]
  if (start || (modifier && !e.altKey && key === 's')) {
    if (!e.repeat && !busy.value) {
      menu.value = ''
      if (e.target instanceof HTMLElement) e.target.blur()
      if (start) start()
      else if (opened.value) save(e.shiftKey)
    }
  } else if (!opened.value || typing) return
  else if (e.code === 'Space' && editor.focused && !e.metaKey && !e.ctrlKey && !e.altKey) {
    if (!e.repeat) playback.toggle(e.shiftKey)
  } else if (modifier) {
    switch (key) {
      case 'x': if (!editor.focused || (!state.selection.count && !selectedBars.value)) return
        void cut(); break
      case 'c': if (!editor.focused || (!state.selection.count && !selectedBars.value)) return
        copy(); break
      case 'v': if (!editor.focused || !clipboard.value) return
        paste(); break
      case 'g': locate(); break
      case 'p': printScore(); break
      case 'z': run(e.shiftKey ? editor.redo : editor.undo); break
      default: return
    }
  } else return
  e.preventDefault()
}
const events = new AbortController()
onMounted(() => {
  const { signal } = events
  document.addEventListener('pointerdown', outside, { signal })
  document.addEventListener('keydown', focusKeys, { signal, capture: true })
  document.addEventListener('keydown', keys, { signal })
  document.addEventListener('fullscreenchange', () => { full.value = !!document.fullscreenElement }, { signal })
  window.addEventListener('popstate', onBack, { signal })
  window.addEventListener('afterprint', () => { print.value = false }, { signal })
})
onScopeDispose(() => events.abort())
watch([() => state.selected, () => state.entering], () => {
  if (state.entering) nextTick(() => view.value?.revealSelection())
})
</script>

<template>
  <div class="workspace" v-if="editor.ready">
    <header v-show="!focusMode" class="top">
      <button v-if="opened" class="wordmark" :disabled="busy" title="返回欢迎页" aria-label="返回欢迎页" @click="backToWelcome">Nota <span>Studio</span></button>
      <a v-else class="wordmark" href="../" target="_blank" rel="noopener noreferrer" title="在新标签页打开 NotaKit 首页">Nota <span>Studio</span></a>
      <nav><button v-for="name in opened ? ['文件','编辑','视图','乐谱','排版','帮助'] : ['文件','帮助']" :key="name" aria-haspopup="menu"
        :aria-expanded="menu === name" @keydown.down.prevent="($event.currentTarget as HTMLButtonElement).click()" @click="fromButton(name, $event)" @mouseenter="menu && !['选区','符号',name].includes(menu) && fromButton(name, $event)">{{ name }}</button></nav>
      <input ref="input" type="file" hidden :accept="extensions.join(',')" @change="readFile" @cancel="editor.focus()" />
      <div v-if="opened" class="title" :title="title">
        <FileMusic /><b>{{ filename }}</b><span v-if="dirty" class="dirty" role="img" aria-label="未保存" title="未保存"></span>
      </div>
      <div v-else class="title"></div>
      <div class="actions">
        <template v-if="opened">
        <button aria-label="打印" title="打印" @click="printScore"><Printer /></button>
        <button title="导出乐谱" @click="open('导出乐谱')"><Download />导出</button><i />
        <button title="符号库与结构" aria-label="切换左侧面板" @click="toggle('left')"><PanelLeft /></button>
        <button title="属性检查器" aria-label="切换右侧面板" @click="toggle('right')"><PanelRight /></button>
        <button title="专注模式 (F9)" aria-label="专注模式" @click="toggleFocus"><Eye /></button>
        </template>
        <button v-if="canFullscreen" :aria-label="full ? '退出全屏' : '全屏'" title="切换全屏" @click="fullscreen">
          <Minimize v-if="full" /><Maximize v-else />
        </button>
      </div>
    </header>
    <FileDrop @open="loadFile" />
    <Welcome v-if="!opened" :installable="!!installPrompt" @install="install"
      @new="startActions.n" @create="quickStart" @open="openFile" @import="startActions.i" />
    <template v-else>
    <section v-if="reminder && installPrompt" class="install-reminder" aria-label="安装提醒" aria-live="polite">
      <strong>将 Nota Studio 安装到桌面</strong>
      <p>下次可以直接打开，离线也能制谱。</p>
      <div class="actions">
        <button @click="reminder = false">不再提醒</button>
        <button class="primary" @click="install">立即安装</button>
      </div>
    </section>
    <Toolbar v-show="!focusMode" />
    <button v-if="focusMode" class="focus-exit" aria-label="退出专注模式" title="退出专注模式 (Esc / F9)" @click="toggleFocus"><X /></button>
    <main :class="{ narrowRight: rightVisible && !leftVisible }">
      <Palette v-show="leftVisible" :style="{width: settings.leftWidth + 'px'}" />
      <Divider v-if="leftVisible" side="left" />
      <section class="desk" aria-label="制谱画布" @contextmenu="contextMenu" @click.capture="rememberTarget" @keydown.capture="rememberTarget">
        <NotaView ref="view" class="score-canvas" :editor="previewEditor ?? editor" scroll-past-ends show-page-numbers :layout-options="{ pagination: continuous ? 'continuous' : 'source' }"
          :page-arrangement="settings.arrangement" :show-breaks="showBreaks"
          :playback="cursor" :follow-playback="follow" @request-tool="scoreTool" @layout="layout" />
        <div v-if="message || state.notice" role="status" class="toast">{{ message || state.notice }}</div>
      </section>
      <Divider v-if="rightVisible" side="right" />
      <Inspector v-show="rightVisible" :style="{width: settings.rightWidth + 'px'}" />
    </main>
    <section v-show="bottom && !focusMode && !(narrow && side)" class="dock">
      <button aria-label="收起底部面板" @click="bottom = undefined; editor.focus()"><X /></button>
      <KeepAlive><NotaKeyboard v-if="bottom === 'keyboard'" :editor="editor" hide-modes @request-tool="request" /></KeepAlive>
      <KeepAlive :key="generation"><NotaLyricsPanel v-if="bottom === 'lyrics'" :editor="editor" /></KeepAlive>
      <PlaybackOptions v-if="bottom === 'playback'" @sounds="open('音源与混音')" @export="open('导出音频')" />
      <div v-if="bottom === 'order'" class="order">
        <b>演奏顺序</b>
        <span v-if="state.orderError">{{ state.orderError }}</span>
        <button v-else v-for="(number,i) in state.playOrder" :key="i" :aria-pressed="number === (bar ?? -1)+1" @click="jump(number-1)">{{ number }}</button>
      </div>
    </section>
    <footer v-show="!focusMode" class="status">
      <b>{{ state.entering ? '录入' : '选择' }}</b><i />
      <button ref="locator" title="定位小节" :disabled="!state.barCount" @click="locate()">
        {{ bar === undefined ? state.barCount + ' 小节' : '第 ' + (bar+1) + ' 小节' }}{{ beat ? ' · ' + beat : '' }}
      </button>
      <span v-if="state.selectedBreak !== undefined">{{ breakAfter === 'page' ? '强制分页' : '强制换行' }}</span>
      <span v-else-if="state.selection.count > 1">已选 {{ state.selection.count }} 个事件</span>
      <span v-else-if="tone">{{ pitchName(tone) }} {{ state.note!.pitches.length > 1 ? '和弦内音' : '' }}</span>
      <span>{{ voice?.voiceLabel }}</span>
      <button v-if="state.beatIssues.length" class="warning" title="前往首个拍数问题 (F8)" @click="jump(state.beatIssues[0].measureIndex)">拍数提示 {{ state.beatIssues.length }}</button>
      <span class="warning" v-if="overflow">{{ overflow }}</span>
      <button class="end" aria-label="录入试听" title="点音、录入和拖动改音时试听" :aria-pressed="preview" @click="playback.togglePreview">
        <Volume2 v-if="preview" /><VolumeX v-else />{{ preparing ? '准备中…' : '试听' }}
      </button>
      <button :aria-pressed="bottom === 'keyboard'" @click="dock('keyboard')"><Keyboard />键盘</button>
      <button :aria-pressed="bottom === 'lyrics'" @click="dock('lyrics')">歌词</button>
      <button :aria-pressed="bottom === 'order'" @click="dock('order')"><ListMusic />演奏顺序</button><i />
      <button title="页面设置" @click="openSettings()"><FileText />{{ continuous ? '连续' : paper }}</button>
      <template v-if="view && view.pageCount > 1">
        <button aria-label="上一页" :disabled="view.pageRange.first <= 1" @click="view.goToPage(view.pageRange.first - 1)"><ChevronLeft /></button>
        {{ view.pageRange.first }}{{ view.pageRange.last > view.pageRange.first ? '–' + view.pageRange.last : '' }} / {{ view.pageCount }}
        <button aria-label="下一页" :disabled="view.pageRange.last >= view.pageCount" @click="view.goToPage(view.pageRange.last + 1)"><ChevronRight /></button>
      </template>
      <button aria-label="缩小" :disabled="state.zoom <= 40" @click="zoom(state.zoom-10)"><Minus /></button>
      <button title="适合宽度" @click="zoom(100)">{{ state.zoom === 100 ? '适合宽度' : state.zoom+'%' }}</button>
      <button aria-label="放大" :disabled="state.zoom >= 300" @click="zoom(state.zoom+10)"><Plus /></button>
    </footer>
    </template>
    <div v-if="menu" popover="manual" class="menu-list" :style="menuPosition" @keydown="stepMenu">
      <div role="menu" :aria-label="menu">
        <button v-for="[name, act, disabled, hint] in menus[menu]" :key="name" role="menuitem" :disabled="disabled"
          :aria-description="typeof act === 'string' ? '在新标签页打开' : undefined" @click="activateItem(act)" :class="{ divided: ['工作台设置…','保存','插入空小节…','速度与表情…','在本节后换行','全部符号…'].includes(name) }">
          {{ name }}
          <ArrowUpRight v-if="typeof act === 'string'" color="var(--muted)" aria-hidden="true" />
          <small v-else-if="hint">{{ hint }}</small>
        </button>
      </div>
      <small v-if="menu === '帮助' && offlineStatus" role="status">{{ offlineStatus }}</small>
    </div>
    <QuickEdit v-if="opened && popup" :key="popupId" />
    <ConfirmDialog v-if="pending" v-bind="pending" danger @cancel="answer(false)" @confirm="answer(true)" />
    <dialog ref="dialog" class="modal" :class="{ obscured: pending, exporting }" :aria-label="modal" @cancel.prevent="close">
      <h2>
        <button v-if="exporting" class="panel-handle" type="button" :aria-label="'移动' + modal + '窗口'" title="拖动面板，也可按方向键移动"
          v-on="exportPanel.handle"><Grip />{{ modal }}</button>
        <template v-else>{{ modal }}</template>
        <button aria-label="关闭" @click="close"><X /></button>
      </h2>
      <SoundLibrary v-if="modal === '音源与混音'" />
      <About v-else-if="modal === '关于 Nota Studio'" />
      <section v-else-if="modal === '工作台设置'" class="preferences">
        <label v-if="opened">默认预览
          <select v-model="settings.defaultPreview" aria-label="默认预览">
            <option v-for="(label,key) in previews" :key="key" :value="key">{{ label }}</option>
          </select>
        </label>
        <label><input type="checkbox" :checked="recovery.enabled" @click.prevent="setRecovery(!recovery.enabled)" />自动恢复</label>
        <p>所有窗口共用一份本机副本，只保留最后修改的乐谱。可在欢迎页恢复，原文件不会被改写。</p>
      </section>
      <div v-else-if="modal === '示例乐谱'" class="samples"><Examples @close="close" /></div>
      <StudioHelp v-else-if="modal === '操作与快捷键'" />
      <Transfer :key="modal" v-else-if="['导入乐谱','导出乐谱','导出音频','打开乐谱','保存乐谱','另存为'].includes(modal)"
        :operation="modal" :picked="picked" @saved="afterSave" @reveal="dialog?.show()" @close="close" />
      <template v-else-if="modal === '新建乐谱'">
        <ModePicker :mode="newMode" @select="newMode = $event" />
        <form class="new-score" @submit.prevent="newScore">
          <label class="score-title">标题<input v-model="newHeader.title" /></label>
          <label>作词<input v-model="newHeader.lyricist" placeholder="选填" /></label>
          <label>作曲<input v-model="newHeader.composer" placeholder="选填" /></label>
          <button>创建</button>
        </form>
        <p v-if="error" role="alert">{{ error }}</p>
      </template>
    </dialog>
    <NotaPanelHost v-if="opened" :key="generation" :editor="editor" hide-modes persistent-categories panel-mode="floating">
      <template #palette="{ category }">
        <div class="workspace detached"><Palette floating :initial="category" /></div>
      </template>
    </NotaPanelHost>

  </div>
  <div v-else-if="editor.failed" class="loader">
    <button @click="editor.retry()">制谱引擎加载失败，点击重试</button>
  </div>
</template>
