<script setup lang="ts">
import { computed, nextTick, onMounted, onScopeDispose, ref, shallowRef, watch } from 'vue'
import { ArrowLeft, ArrowUpRight, ChevronLeft, ChevronRight, Download, FileMusic, FileText, Keyboard, ListMusic, Maximize, Minimize, Minus,
  PanelLeft, PanelRight, Plus, Printer, Eye, Volume2, VolumeX, X } from '@lucide/vue'
import { NotaKeyboard, NotaLyricsPanel, NotaPanelHost, NotaView, pitchName, shortcuts, type LayoutSize, type ToolRequest } from '@notakit/vue'
import { arrangements, createWorkspace, modes } from './composables/workspace'
import { useScoreZoom } from './composables/scoreZoom'
import { useInstallation } from './composables/installation'
import Divider from './components/Divider.vue'
import Palette from './components/editing/Palette.vue'
import Inspector from './components/editing/Inspector.vue'
import Toolbar from './components/editing/Toolbar.vue'
import type { OpenFile } from './composables/scoreFile'
import { extensions } from './services/files'
import Transfer from './components/files/Transfer.vue'
import PlaybackOptions from './components/playback/PlaybackOptions.vue'
import StudioHelp from './components/StudioHelp.vue'
import ScoreSettings from './components/settings/ScoreSettings.vue'
import ModePicker from './components/settings/ModePicker.vue'
import Welcome from './components/files/Welcome.vue'
import FileDrop from './components/files/FileDrop.vue'
import Examples from './components/files/Examples.vue'
import About from './components/About.vue'

const { editor, state, settings, panels, run, notify, message, request, tool, view, bottom, focusMode,
  showBreaks, breakAfter, canBreak, setBreak,
  jump, zoom, toggle, dock, title, scoreFile, playback, voice, tone, bar, inspect } = createWorkspace(symbolMenu, openSettings)
const { opened, filename, dirty, current, generation, busy, canWrite } = scoreFile
const { state: recovery, setEnabled: setRecovery } = scoreFile.recovery
const { prompt: installPrompt, install, offlineStatus, reminder, afterSave } = useInstallation(notify)
watch(generation, () => { reminder.value = false })
const linked = computed(() => canWrite && !!current.value?.handle)
useScoreZoom(view, editor)
const input = ref<HTMLInputElement>()
const picked = shallowRef<OpenFile>()
const { cursor, follow, preview, preparing } = playback
const newTitle = ref('')
const newMode = ref<keyof typeof modes>('mixed')
const error = ref('')
const menu = ref('')
const symbol = ref('')
const favorite = computed(() => settings.favorites.includes(symbol.value))
const menuPosition = ref({ left: '', top: '' })
const dialog = ref<HTMLDialogElement>()
const modal = ref('')
const destination = ref(1)
const amount = ref(1)
const full = ref(false)
const canFullscreen = document.fullscreenEnabled
const overflow = ref('')
const print = ref(false)
const paper = computed(() => typeof state.print.paper === 'string' ? state.print.paper : state.print.paper ? '自定义' : '连续')
const continuous = computed(() => !print.value && settings.continuous)
const beat = computed(() => state.beat && '第 ' + state.beat.number + (state.beat.numerator ? ' + ' + state.beat.numerator + '/' + state.beat.denominator : '') + ' 拍')
const layout = (size: LayoutSize) => { overflow.value = size.overflowMessage ?? '' }
const settingsSection = ref<NonNullable<ToolRequest['settingsSection']>>('display')
function openSettings(section: ToolRequest['settingsSection'] = 'display') {
  settingsSection.value = section
  open('页面设置')
}
function open(name: string) {
  error.value = ''
  newTitle.value = ''
  modal.value = name
  if (name === '保存乐谱') return
  if (name === '定位小节') destination.value = (bar.value ?? 0) + 1
  nextTick(() => {
    dialog.value?.showModal()
    if (name === '新建乐谱' || name === '定位小节' || name === '插入空小节') dialog.value?.querySelector('input')?.select()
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
function onBack() {
  if (!opened.value || history.state?.notaStudioScore) return
  if (!busy.value) {
    menu.value = ''
    if (modal.value) close()
    scoreFile.closeScore()
  }
  // 浏览器此时已经退回欢迎页的记录。取消放弃修改时恢复返回入口。
  if (opened.value) enterWorkspace()
}
function showMenu(name: string, x: number, y: number) {
  menuPosition.value = { left: Math.max(0, Math.min(x, innerWidth-224)) + 'px', top: y + 'px' }
  menu.value = name
  nextTick(() => {
    const list = document.querySelector<HTMLElement>('.menu-list')
    if (list && !list.matches(':popover-open')) list.showPopover?.()
    if (list && list.offsetHeight + y > innerHeight) menuPosition.value.top = Math.max(2, innerHeight-list.offsetHeight-3) + 'px'
  })
}
function contextMenu(e: MouseEvent) {
  if (e.defaultPrevented) return
  e.preventDefault()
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
  showMenu(name, rect.left, rect.bottom)
}
function outside(e: Event) {
  if (!(e.target as Element).closest('.menu-list, [aria-haspopup="menu"]')) menu.value = ''
}
async function fullscreen() {
  try {
    if (document.fullscreenElement) await document.exitFullscreen()
    else await document.documentElement.requestFullscreen()
  } catch { notify('当前浏览器未允许全屏') }
}
function printScore() {
  panels.close()
  print.value = true
  nextTick(() => window.print())
}
function quickStart(mode: keyof typeof modes) {
  newTitle.value = ''
  newMode.value = mode
  newScore()
}
function newScore() {
  try {
    scoreFile.switchTo(() => {
      editor.load('[nota view=' + newMode.value + ',time=4/4,key=C,paper=A4]')
      if (newTitle.value.trim()) editor.setHeader({ title: newTitle.value.trim() })
      editor.setEntering(true)
    }, newTitle.value.trim() ? { unsaved: true } : { blank: true })
    close()
  } catch (e) {
    if (modal.value) error.value = (e as Error).message
    else notify((e as Error).message)
  }
}
function save(as = false) {
  if (busy.value) return
  open(as || !linked.value ? '另存为' : '保存乐谱')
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
const menus = computed<Record<string, Item[]>>(() => ({
  文件: opened.value ? [
    ...startItems.value,
    ['保存', () => save(), !linked.value || busy.value, shortcuts.command('S')],
    ['另存为…', () => save(true), busy.value, shortcuts.command('S', true)],
    ['导出乐谱…', () => open('导出乐谱')], ['打印…', printScore, false, shortcuts.command('P')],
    ['打开示例…', () => open('示例乐谱'), busy.value],
    ['关闭乐谱', backToWelcome, busy.value],
    preferences,
  ] : [...startItems.value, preferences],
  编辑: [
    ['撤销', () => run(editor.undo), !editor.canUndo, shortcuts.undo], ['重做', () => run(editor.redo), !editor.canRedo, shortcuts.redo],
    ['删除选中内容', () => run(editor.remove), !editor.canRemove, 'Del'],
    ['选中所在小节', () => jump(bar.value!), bar.value === undefined], ['定位小节…', () => open('定位小节'), !state.barCount, shortcuts.command('G')],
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
    ['专注模式', toggleFocus, false, 'F9'],
    ...(document.fullscreenEnabled ? [[full.value ? '退出全屏' : '全屏', fullscreen] as Item] : []),
  ],
  添加: [
    ['空小节…', () => open('插入空小节')], ['谱表与声部…', () => tool('voices')], ['倚音与奏法…', () => tool('playing')],
    ['速度与表情…', () => tool('tempo')], ['连音组…', () => tool('tuplet')], ['和声与歌词…', () => tool('harmony')],
    ['反复与跳转…', () => tool('repeats')], ['留空与标注…', () => tool('blanks')], ['全部符号…', () => tool('marks')],
  ],
  排版: [
    ['页面设置…', () => openSettings()], ['谱头…', () => openSettings('header')], ['字体…', () => openSettings('fonts')], ['调号…', () => tool('key')],
    ['拍号…', () => tool('time')], ['谱号…', () => tool('clef')],
    ...breakItems.value,
  ],
  帮助: [
    ...(installPrompt.value ? [['安装 Nota Studio…', install] as Item] : []),
    ['操作与快捷键', () => open('操作与快捷键')],
    ['NotaKit 首页', '../'], ['Playground', '../playground/'],
    ['关于 Nota Studio', () => open('关于 Nota Studio')],
  ],
  符号: [[favorite.value ? '从常用移除' : '添加到常用', toggleFavorite]],
  选区: state.selectedBreak !== undefined ? breakItems.value.filter(([, , disabled]) => !disabled) : [
    ['查看属性', () => { settings.right = true; focusMode.value = false; inspect('selection') }],
    ['选中所在小节', () => jump(bar.value!), bar.value === undefined], ['添加符号…', () => tool('marks')],
    ...breakItems.value,
    ['清空本小节', () => run(() => editor.clearMeasure()), !editor.getMeasure()?.count],
    ['删除选中内容', () => run(editor.remove), !editor.canRemove],
  ],
}))
function toggleFocus() {
  focusMode.value = !focusMode.value
  menu.value = ''
  panels.closeAll()
  nextTick(editor.focus)
}
function focusKeys(e: KeyboardEvent) {
  if (!opened.value || e.defaultPrevented || e.isComposing || document.querySelector('dialog[open]')) return
  if (e.key !== 'F9' && !(e.key === 'Escape' && focusMode.value && !menu.value && !panels.hasOpenPanels)) return
  e.preventDefault()
  e.stopPropagation()
  if (!e.repeat) toggleFocus()
}
function keys(e: KeyboardEvent) {
  if (e.defaultPrevented || e.isComposing || document.querySelector('dialog[open]')) return
  const key = e.key.toLowerCase()
  const modifier = e.ctrlKey || e.metaKey
  const typing = (e.target as Element).closest('input, textarea, select, [contenteditable]')
  const start = !typing && !e.altKey && !e.shiftKey && (modifier || !opened.value) && startActions[key]
  if (e.key === 'Escape' && menu.value) {
    menu.value = ''
    editor.focus()
  } else if (start || (modifier && !e.altKey && key === 's')) {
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
      case 'g': open('定位小节'); break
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
watch(() => state.selected, () => {
  if (state.entering) nextTick(() => view.value?.revealSelection())
})
</script>

<template>
  <div class="workspace" v-if="editor.ready">
    <header v-show="!focusMode" class="top">
      <button v-if="opened" :disabled="busy" title="返回欢迎页" aria-label="返回欢迎页" @click="backToWelcome"><ArrowLeft /></button>
      <a class="wordmark" href="../" target="_blank" rel="noopener noreferrer" title="在新标签页打开 NotaKit 首页">Nota <span>Studio</span></a>
      <nav><button v-for="name in opened ? ['文件','编辑','视图','添加','排版','帮助'] : ['文件','帮助']" :key="name" aria-haspopup="menu"
        :aria-expanded="menu === name" @click="fromButton(name, $event)" @mouseenter="menu && !['选区','符号',name].includes(menu) && fromButton(name, $event)">{{ name }}</button></nav>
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
    <main>
      <Palette v-show="settings.left && !focusMode" :style="{width: settings.leftWidth + 'px'}" />
      <Divider v-if="settings.left && !focusMode" side="left" />
      <section class="desk" aria-label="制谱画布" @contextmenu="contextMenu">
        <NotaView ref="view" class="score-canvas" :editor="editor" scroll-past-ends show-page-numbers :layout-options="{ pagination: continuous ? 'continuous' : 'source' }"
          :page-arrangement="settings.arrangement" :show-breaks="showBreaks"
          :playback="cursor" :follow-playback="follow" @request-tool="request" @layout="layout" />
        <div v-if="message || state.notice" role="status" class="toast">{{ message || state.notice }}</div>
      </section>
      <Divider v-if="settings.right && !focusMode" side="right" />
      <Inspector v-show="settings.right && !focusMode" :style="{width: settings.rightWidth + 'px'}" @settings="openSettings" />
    </main>
    <section v-if="bottom && !focusMode" class="dock">
      <button aria-label="收起底部面板" @click="bottom = undefined; editor.focus()"><X /></button>
      <NotaKeyboard v-if="bottom === 'keyboard'" :editor="editor" hide-modes panel-mode="floating" />
      <NotaLyricsPanel v-else-if="bottom === 'lyrics'" :editor="editor" />
      <PlaybackOptions v-else-if="bottom === 'playback'" />
      <div v-else class="order">
        <b>演奏顺序</b>
        <span v-if="state.orderError">{{ state.orderError }}</span>
        <button v-else v-for="(number,i) in state.playOrder" :key="i" :aria-pressed="number === (bar ?? -1)+1" @click="jump(number-1)">{{ number }}</button>
      </div>
    </section>
    <footer v-show="!focusMode" class="status">
      <b>{{ state.entering ? '录入' : '选择' }}</b><i />
      <button title="定位小节" :disabled="!state.barCount" @click="open('定位小节')">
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
    <div v-if="menu" popover="manual" class="menu-list" :style="menuPosition" @keydown.esc="menu = ''">
      <div role="menu" :aria-label="menu">
        <button v-for="[name, act, disabled, hint] in menus[menu]" :key="name" role="menuitem" :disabled="disabled"
          :aria-description="typeof act === 'string' ? '在新标签页打开' : undefined" @click="activateItem(act)">
          {{ name }}
          <ArrowUpRight v-if="typeof act === 'string'" color="var(--muted)" aria-hidden="true" />
          <small v-else-if="hint">{{ hint }}</small>
        </button>
      </div>
      <small v-if="menu === '帮助' && offlineStatus" role="status">{{ offlineStatus }}</small>
    </div>
    <dialog ref="dialog" class="modal" :aria-label="modal" @cancel.prevent="close">
      <h2>{{ modal }}<button aria-label="关闭" @click="close"><X /></button></h2>
      <About v-if="modal === '关于 Nota Studio'" />
      <section v-else-if="modal === '工作台设置'" class="preferences">
        <label><input type="checkbox" :checked="recovery.enabled" @click.prevent="setRecovery(!recovery.enabled)" />自动恢复</label>
        <p>所有窗口共用一份本机副本，只保留最后修改的乐谱。可在欢迎页恢复，原文件不会被改写。</p>
      </section>
      <div v-else-if="modal === '示例乐谱'" class="samples"><Examples @close="close" /></div>
      <StudioHelp v-else-if="modal === '操作与快捷键'" />
      <ScoreSettings v-else-if="modal === '页面设置'" :initial="settingsSection" @close="close" />
      <form v-else-if="modal === '定位小节'" @submit.prevent="jump(destination-1); close()">
        <label>小节号<input type="number" required min="1" :max="state.barCount" v-model.number="destination" /></label><button>前往</button>
      </form>
      <form v-else-if="modal === '插入空小节'" @submit.prevent="run(() => editor.insertBlankMeasures(amount, state.lastSelectedBar)); close()">
        <label>数量<input type="number" required min="1" max="256" v-model.number="amount" /></label><button>插入</button>
      </form>
      <Transfer v-else-if="['导入乐谱','导出乐谱','打开乐谱','保存乐谱','另存为'].includes(modal)"
        :operation="modal" :picked="picked" @saved="afterSave" @reveal="dialog?.showModal()" @close="close" />
      <template v-else-if="modal === '新建乐谱'">
        <ModePicker :mode="newMode" @select="newMode = $event" />
        <form @submit.prevent="newScore">
          <label>标题<input v-model="newTitle" placeholder="未命名乐谱" /></label><button>创建</button>
        </form>
        <p v-if="error" role="alert">{{ error }}</p>
      </template>
    </dialog>
    <NotaPanelHost v-if="opened" :key="generation" :editor="editor" hide-modes persistent-categories panel-mode="floating" />
  </div>
  <div v-else class="loader">
    <button v-if="editor.failed" @click="editor.retry()">制谱引擎加载失败，点击重试</button>
    <span v-else>正在加载制谱引擎…</span>
  </div>
</template>
