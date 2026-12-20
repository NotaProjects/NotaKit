# Vue 3 接入

`@notakit/vue` 提供默认编辑器 `NotaEditor`，也可以把工具栏、谱面和软键盘分开放置。单独展示时，`NotaView` 接收 [NotaScript](music-syntax.md) 文本或 [NotaScore](score-model.md) 对象。同一页面中，使用同一份 Vue 包模块的组件会复用 WASM、字体和字形表。如果应用打包了多份模块，每份都会单独初始化。

谱面和编辑器跟随容器的 CSS `color-scheme`。设为 `light dark` 跟随系统，或指定 `dark`、`light`。暗色下谱线、音符及独立符号显示为白色，白纸预览容器请设为 `light`。打印及导出 SVG 保留原始墨色。

要自己做操作界面，先看 [Headless Editor](#headless-editor)。要单独使用官方面板、切换嵌入和弹窗或拦截打开请求，见[面板与打开请求](#面板与打开请求)。

## 本地安装

从 GitHub Releases 下载 `notakit-vue-<版本>.tgz`，或按 [README](../README.md#运行) 构建引擎后运行 `pnpm pack:vue`。包版本取自当前提交的[发布标签](../README.md#自动构建)。没有版本标签时使用 Alpha 开发版号，未提交的改动不会改变版本号。

将安装包复制到使用 Vue 3.5 的 Vite 项目，按实际文件名安装。

```sh
pnpm add ./notakit-vue-0.1.0.tgz
```

组件包包含 WASM、字体、类型声明和许可。Vite 按项目的 `base` 处理资源地址，使用组件的项目无需安装 Rust。

## 编辑与预览

在 [Playground 的接入选项](https://notaprojects.github.io/NotaWebsite/playground/#setup) 中选取「标题与署名」示例，修改主色、谱式和输入方式，观察谱面和生成的 Vue 代码。勾选「临时隐藏谱头」会生成 `:layout-options="{ showHeader: false }"`，保留原始谱码。复制代码时会带上当前乐谱，请先检查标题和歌词。

Playground 只记住界面偏好，乐谱随页面关闭而丢弃。文件拖入和下载分享由演示页面实现。嵌入组件后，保存位置与时机由宿主决定，详见[保存方式](capabilities.md#保存方式)。

```vue
<script setup lang="ts">
import { ref } from 'vue'
import { NotaEditor, NotaView, type EditorMode } from '@notakit/vue'
import '@notakit/vue/style.css'

const source = ref('[nota view=mixed,time=4/4] C4 E4 G4/2 |]')
const mode = ref<EditorMode>('mixed')
const ready = ref(false)
</script>

<template>
  <NotaEditor
    v-model:source="source"
    v-model:mode="mode"
    :keyboard-tools="['blanks', 'lyrics']"
    @ready="ready = $event"
  />
  <NotaView v-if="ready" :source="source" :width="360" />
</template>
```

需要取消编辑时，用独立的草稿绑定 `source`，确认后才替换原文。解析失败时，编辑器保留最近一次有效谱面，通过 `source-error` 报告错误。仅在当前内容 `ready(true)` 时保存或导出。要保留结构化数据，可参考[保存方式](capabilities.md#保存方式)。

## 自定义编辑布局

在父组件的 `setup` 里调用一次 `useNotaEditor()`。把同一个实例交给三个组件，就能在题目里点选音符，在顶部改变时值，再从底部键盘输入音符。工具栏和键盘可以同时使用，也可以只挂载其中一个。两者同时显示时，撤销、重做、录入、退格、设置和帮助集中在工具栏上。隐藏工具栏后，软键盘会在音区两侧显示这些按钮。

```vue
<script setup lang="ts">
import { ref } from 'vue'
import { NotaToolbar, NotaView, NotaKeyboard, useNotaEditor } from '@notakit/vue'
import '@notakit/vue/style.css'

const editor = useNotaEditor({ source: 'C4 D4 E4 F4' })
const view = ref<InstanceType<typeof NotaView>>()
const locked = ref(false)
</script>

<template>
  <header><NotaToolbar :editor="editor" /></header>
  <article>
    <p>请修改第二个音的时值。</p>
    <NotaView ref="view" :editor="editor" :readonly="locked" />
  </article>
  <aside><NotaView :editor="editor" mode="jianpu" readonly /></aside>
  <footer><NotaKeyboard :editor="editor" /></footer>
</template>

<style scoped>
footer { position: sticky; bottom: 0 }
</style>
```

| 用法 | 行为 |
| --- | --- |
| `<NotaEditor />` | 自带实例和默认布局，通过 `input-mode` 在软键盘和工具栏间切换 |
| `<NotaView :source="score" />` | 独立展示，直接排版，不创建编辑会话 |
| `<NotaView :editor="editor" />` | 允许点选、框选、拖动和键盘输入，多个视图共用选区、时值和撤销历史 |
| `<NotaView :source="score" :editor="editing ? editor : null" />` | 传入实例时编辑会话里的谱，传入 `null` 时只读展示 `source` |
| `<NotaView v-model:source="score" :editor="editing ? editor : null" />` | 从绑定值载入，编辑时按原类型回写，解绑后继续展示最新内容 |
| `<NotaView :editor="editor" readonly />` | 跟随已提交的谱面，不接收本地编辑操作，也不显示选区、光标或缺拍提示 |

### 在展示和编辑之间切换

在「谱面设置 → 谱头」填写标题、副标题、作词、作曲、编曲和其他署名。默认显示有内容的项目。关闭「显示谱头」后，文字随谱保存，排版和导出不留空位。也可调用 `editor.getHeader()` 和 `editor.setHeader({ title: '茉莉花', composer: null })`，省略的字段保持原值。

宿主通过 `layoutOptions` 临时覆盖排版。编辑、预览、打印和 SVG 使用同一份配置，原始谱码与撤销历史保持不变。

```vue
<script setup lang="ts">
import { ref } from 'vue'
import { NotaEditor, NotaView, type LayoutOptions } from '@notakit/vue'

const source = ref('C4 | !pageBreak D4')
const examLayout = { showHeader: false, pagination: 'continuous' } satisfies LayoutOptions
</script>

<template>
  <NotaEditor v-model:source="source" :layout-options="examLayout" />
  <NotaView :source="source" :layout-options="{ ...examLayout, columnWidthMm: 125 }" />
</template>
```

| 字段 | 默认行为 | 宿主覆盖 |
| --- | --- | --- |
| `showHeader` | 遵循谱内显示设置 | `false` 隐藏谱头及编辑器的谱头设置入口。曲名和署名仍随原谱保存 |
| `pagination` | `'source'` 遵循谱内纸型与换页 | `'continuous'` 忽略纸型，强制换页按换行显示。编辑器隐藏纸型与换页操作 |
| `columnWidthMm` | 使用谱内宽度或组件的 `width` | 单位为毫米，须大于左右留白之和（10 pt，约 3.528 mm），最大 2000 mm。连续排版时覆盖谱内印刷宽度，五线谱末行也会铺满栏内可用空间。分页时由纸张和页边距决定版心 |

拆分组件时，在 `useNotaEditor({ layoutOptions: examLayout })` 设置默认值。绑定同一实例的 `NotaView` 按字段继承，也可用 `:layout-options="{ pagination: 'source', showHeader: true }"` 同时预览原稿。单独指定视图配置不会改变共享工具栏。

浏览器和 Node 均可调用 `renderSvg(source, { layoutOptions: examLayout })`。若曲名是试题答案，发给学生的谱源也应去掉相关字段。

希望退出编辑后保留修改时，用 `v-model:source` 绑定题目的谱。接入实例时，`NotaView` 从绑定值载入乐谱。编辑、撤销和重做都会更新绑定值，选区变化和拖动预览不会触发回写。

```vue
<script setup lang="ts">
import { ref } from 'vue'
import { NotaView, useNotaEditor } from '@notakit/vue'
import '@notakit/vue/style.css'

const source = ref('C4 D4 E4 F4')
const editing = ref(false)
const editor = useNotaEditor()
</script>

<template>
  <button @click="editing = !editing">{{ editing ? '完成' : '编辑' }}</button>
  <NotaView v-model:source="source" :editor="editing ? editor : null" />
</template>
```

- `v-model:source` 传入 NotaScript 字符串就回写字符串，传入 NotaScore 对象就回写新的 NotaScore 对象，保留谱名、署名和内部 ID，不修改原对象。对象模式无需转成谱码或 JSON 字符串。
- 绑定期间，父组件替换谱源也会更新编辑器。重新接入同一个实例时，内容相同会保留选区和撤销历史。多视图共用一个编辑器时，建议只在一个视图上绑定数据，其他视图仅传 `editor`。无需再给 `useNotaEditor()` 传入同一份 `source` 或手动处理 `onSourceChange`。
- 普通 `:source` 是单向展示。传入实例时使用会话里的乐谱，传入 `null` 后显示父组件提供的 `source`，不会自动回写。
- 仅写 `<NotaView :editor="editing ? editor : null" />` 时，解绑后保留最后一次提交的静态谱面，可打印和导出。首次传入 `null` 且没有谱源时留空，发出 `ready(false)`。解绑后不再跟随原实例的修改。
- 显式 `readonly` 始终禁止本地编辑，已绑定的数据仍会同步。需要跟随实例的后续修改但暂时不允许本地编辑时，用 `<NotaView :editor="editor" :readonly="!editing" />`。

`readonly` 只限制这一个视图，工具栏、软键盘和其他可编辑视图仍可以修改同一份谱。需要冻结整题时，也要隐藏或禁用对应的输入控件。切换实例、切成只读或卸载视图都会取消当前手势并清理监听，其他视图继续工作。视图全部卸载后，历史仍由创建实例的父组件保留。

### 在试卷中切换编辑目标

[题干插谱示例](https://notaprojects.github.io/NotaWebsite/playground/#inline)把短谱放在题干和选项里。编辑弹窗使用独立草稿，确认后只替换选中的谱例，取消则丢弃本次修改。

在 [Playground 的乐理试卷](https://notaprojects.github.io/NotaWebsite/playground/#exam)里，每道题有自己的 `source`。只有当前题目的 `NotaView` 接收编辑实例，其他题目传入 `null`。点「完成」后所有题目都只读，工具栏和键盘一起卸载。

```vue
<script setup lang="ts">
import { ref } from 'vue'
import { NotaKeyboard, NotaToolbar, NotaView, useNotaEditor } from '@notakit/vue'
import '@notakit/vue/style.css'

const editor = useNotaEditor()
const active = ref(0)
const questions = ref([
  { title: '请补全旋律的最后两拍。', source: '[nota time=4/4] C4 D4 E4 G4 | G4 E4' },
  { title: '请用简谱续写一个小节。', source: '[nota view=jianpu,time=4/4] C4 E4 G4 G4 | _ |]' },
])
</script>

<template>
  <NotaToolbar v-if="active >= 0" :editor="editor" hide-modes />
  <article v-for="(q, i) in questions" :key="i">
    <h3>{{ q.title }}</h3>
    <button @click="active = active === i ? -1 : i">{{ active === i ? '完成' : '编辑' }}</button>
    <NotaView v-model:source="q.source" :editor="active === i ? editor : null" />
  </article>
  <NotaKeyboard v-if="active >= 0" :editor="editor" hide-modes />
</template>
```

切题时，前一题的修改已经写回它自己的 `source`。载入不同内容会重建选区和撤销历史。需要每道题都保留独立历史的应用，可以在首次编辑某题时为它创建独立实例，并让工具栏和键盘跟随当前实例。

### 浮动工具栏和可收起的软键盘

[浮动工具栏示例](https://notaprojects.github.io/NotaWebsite/playground/#floating)在桌面和手机上都把 `NotaToolbar` 放在可移动的容器里，把 `NotaKeyboard` 放在底部。拖动上沿或聚焦手柄后按方向键，可以把工具栏移出谱面，在浏览器可视区域内摆放。点击谱面上方的空停靠位或工具栏上的「归位」即可放回。点「收起软键盘」腾出谱面空间，再点「展开软键盘」继续编辑。

布局由宿主页面控制。工具栏和谱面分别放置。拖动时，停靠位保留原高度并捕获指针，Vue 的 `<Teleport to="body">` 把工具栏移到页面外层。工具栏与谱面仍使用同一个 `editor`，音符拖动由 `NotaView` 处理。用 `v-if` 挂载或卸载控件，把 `useNotaEditor()` 留在父组件里，选区和撤销历史就能保留。打印时隐藏手柄、开关和底栏，谱面会自动使用干净的打印副本。

自制工具栏可以从 `@notakit/vue` 导入 `NotaToolButton` 和 `useFloatingPanel`。按钮通过默认插槽显示内容，`label` 提供无障碍名称，`shortcut`、`hint` 和 `disabled` 可选。`useFloatingPanel(panel, home?)` 接受面板和停靠位的元素引用。将返回的 `floating` 绑定到面板的 `:style`，在手柄上使用 `v-on="handle"`，调用 `reset()` 归位。在浮动工具栏示例中点「接入代码」可查看实现。

在「自由组合」里点「接入代码」可复制所选场景的完整 Vue 示例。示例使用当前谱码、当前题号和控件开关状态，浮动示例包含拖动和边界处理。切换场景保留本页的乐谱，刷新页面会恢复初始示例。

### 状态与控制

- **实例**负责文档和编辑命令。`useNotaEditor({ source, mode, keyboardTools })` 接收初始谱码、谱式和键盘快捷位。可传入 `onSourceChange`、`onModeChange`、`onSourceError`。要跟随外部响应式数据，可用 `get source() { return source.value }` 传入，并在 `onSourceChange` 中更新该值。
- **初始化**在组件挂载后进行。`editor.ready` 表示会话已建立，`editor.error` 提供外部谱码错误，`editor.failed` 表示加载失败，可调用 `editor.retry()`。创建实例的组件卸载时自动释放会话，提前结束可调用 `dispose()`。释放后停止文档订阅、视图谱源绑定和面板布局同步。重复释放不会再次销毁会话。
- **读写**使用 `load(script)`、`getSource()`、`getScore()`、`getScoreJSON()`、`replaceScore(score)`、`draft()`、`restore(data)`。省略初始 `source` 可编辑结构化乐谱，`replaceScore` 接受 NotaScore 对象或保存的整谱 JSON 字符串。用 `canUndo`、`canRedo` 和 `undo()`、`redo()` 接入自定义按钮。
- **视图**用 `mode` 和 `width` 覆盖本地谱式和排版宽度，可编辑视图还能用 `zoom` 指定显示百分比。省略时跟随编辑器的默认设置。`editor.setMode('mixed')` 改变共享谱式。`editor.focus()` 回到最近使用的可编辑视图，`view.value?.focus()` 指定当前视图。默认组件的 ref 通过 `.editor` 提供同一个实例。
- **导出**等目标视图发出 `ready(true)` 后，调用 `await view.value!.exportSvg()`。每张谱按自己的宽度和谱式导出。默认组件的 ref 也保留 `exportSvg()`。

拖动时，只有当前视图根据临时音高重排符干和加线，直接借用原会话。松手后一次提交，取消不写入历史。打印和 SVG 导出使用最后一次提交的谱面，不包含临时预览和编辑提示。

## Headless Editor

[Playground · 自定义控件](https://notaprojects.github.io/NotaWebsite/playground/#headless) 默认只挂载谱面和自制的工具栏、键盘。点击「全部力度」可单独使用官方力度面板。打开右上方的工具栏和软键盘，可以用官方控件继续编辑，或撤销刚才的操作。「接入代码」包含当前谱码和控件开关状态。

`useNotaEditor()` 在 Vue 的 `setup` 中创建实例，在挂载后初始化。可以把实例作为普通 prop 传给任意子组件。官方组件、面板、实体键盘快捷键和自定义控件通过同一套公开状态与命令操作乐谱。只做命令编辑时可以不挂载视图。

```vue
<script setup lang="ts">
import { ref } from 'vue'
import { NotaView, useNotaEditor } from '@notakit/vue'
import '@notakit/vue/style.css'

const source = ref('C4 D4 E4 F4')
const editor = useNotaEditor()
const { state } = editor
</script>

<template>
  <div v-if="editor.ready && !editor.error">
    <button :aria-pressed="state.entering" @click="editor.setEntering(!state.entering)">连续录入</button>
    <button :aria-pressed="state.duration === 'eighth'" @click="editor.setDuration('eighth')">八分音符</button>
    <button :disabled="!editor.canSetDynamic" @click="editor.setDynamic('mf')">中强</button>
    <button :disabled="!editor.canUndo" @click="editor.undo()">撤销</button>
    <button :disabled="!editor.canRedo" @click="editor.redo()">重做</button>
    <output>已选 {{ state.selection.count }} 个音符</output>
  </div>
  <NotaView v-model:source="source" :editor="editor" />
  <button v-for="key in state.pitchKeys" :key="key.label" :disabled="!editor.canWritePitch"
    @click="editor.writePitch(key.pitch)">{{ key.label }}</button>
</template>
```

`editor.state` 是引用稳定的只读响应式对象，能安全地写 `const { state } = editor`。模板、`computed` 和 `watch` 里直接读取 `state.duration` 或 `editor.canUndo`。把布尔值或字符串提前解构为普通变量只会得到当时的值。需要显式类型时从 `@notakit/vue` 导入 `NotaEditorInstance`、`NotaEditorState`、`Duration`、`PitchInput`、`Dynamic` 等。

### 制谱工作台集成

[Nota Studio](https://nota.tonyliu.net/) 展示通过公开入口组合工具栏、属性检查器、符号库和纸张视图的完整应用。Studio 使用无谱码绑定的 `useNotaEditor()`。保存可以订阅 `editor.onDocumentChange(listener)`，返回值用于退订。该回调按 Vue 更新批次合并，载入另一份乐谱、改变谱式、修改内容和撤销重做均可触发。初次就绪、选音和缩放不触发。请在编辑器就绪后单独处理初始载入。

- `state.selectedNotes` 按选区索引给出各事件的只读属性，可用来判断多选是否含多个时值或力度。
- `state.beat` 按当前拍号的分母 `unit` 计拍。拍号为 4/4 时，第二个八分音符的位置为 `{ number: 1, numerator: 1, denominator: 2, unit: 4 }`，即第一拍后半拍。没有确定位置或拍号时返回 `undefined`。`state.beatIssues` 给出拍数不足或超出的小节。
- 通过 `NotaView` 组件引用读取 `currentPage` 和 `pageCount`。页码从 1 开始，未排版时为 0。用 `goToPage(2)` 翻到第二页。调用 `editor.selectMeasure(3)` 后等待 `nextTick()`，再调用视图的 `revealSelection()` 可滚动至第四小节。
- 自定义工具栏可以挂载 `<NotaPanelHost :editor="editor" panel-mode="floating" />`，使用 `useNotaPanels(editor).open({ kind: 'marks', category: '和声与歌词', markName: 'roman' })` 直接预选罗马数字表单。预选本身不写谱。`markCatalog` 和 `markLabels` 可用于分类和搜索，`<NotaGlyph name="fermata" />` 可复用符号图形。按钮的可访问名称由宿主提供。

### 状态与命令速查

下表的状态从 `editor.state` 读取，命令和 `can…` 属性在 `editor` 上。音符索引、小节索引均从 0 开始。选区可以不连续，批量操作按 `selection.indices` 处理。`tone` 是和弦内的音 ID，`selected` 是当前音符索引。

| 操作 | 只读状态 | 公开方法与可用条件 |
| --- | --- | --- |
| 选音 | `selection.count`、`indices`、`first`、`last`、`contiguous`，另有 `selected`、`note`、`tone`、`position` | `select(index, extend?, tone?)`，`select(-1)` 清空，`selectNotes(indices, focus?)`，`moveSelection(delta, extend?)` |
| 印刷小节号 | `getBarNumber(bar)` | `setBarNumber(bar, number)`，小节下标从 0 开始，空字符串清除编号 |
| 连音括号 | `getTuplets().existing?.bracket` | `setTuplet(count, normal, 'apply', bracket)`，`true` 显示，`false` 只显示数字，`null` 自动 |
| 谱内填词 | 选音按 `⌘L`（Windows 用 `Ctrl+L`）或 `F2`，也可点击已有歌词 | `editLyrics(verse = 1)` 从选中音符开始，中文组词确认后逐字分配，跳过休止符和已设置的延音。空格或 Tab 前进，Shift + Tab 返回，回车换段，上下键切段，Esc 退出 |
| 一字多音 | `getLyricEnd(index, verse)` 返回末音索引 | `setLyricEnd(index, verse, last)`，末音与起音相同可取消延音。一音多字直接在歌词面板同一格输入 |
| 歌词位置 | `getLyricPosition(index, verse)` | `setLyricPosition(index, verse, position)`，段号从 1 开始，位置选 `single`、`begin`、`middle`、`end`，空字符串清除设置 |
| 声部与小节 | `lanes`、`lane`、`currentLane`、`sameLane`、`measure` | `setLane(lane)`，`getMeasure(bar?)`，`selectMeasure(bar, at?)`，`editMeasure(bar, action, at?, policy?)`，`insertBlankMeasures(count, after?)`，`clearMeasure(bar?)` |
| 编制与选段 | `getStructure(bar)` 返回各声部及其所属谱表、分部和缺席状态 | `addStructure(level, target, name, clef)`、`renameStructure(level, target, name)`、`deleteStructure(level, target)`、`setAbsent(bar, voice, absent)`、`moveToVoice(voice)`、`copyToMeasure(bar, voice)` |
| 重复与分组 | `currentRepeat()`、`affectsRepeat(bar, action)`、`state.playOrder`、`state.orderError` | `editRepeat('expand' 或 'remove')`、`groupMeasures('RepeatBars' 或 'MultiRest')`。插删策略 `expand` 先展开受影响的重复，`relative` 保留相对引用 |
| 固定拍位与事件 | `state.structuredOnly`、`hiddenRests()` | `addFixedMark(bar, voice, offset, name, text)`、`insertGrace(step, octave, alter, unit, after)`、`setRestHidden(index, hidden)` |
| 录音符 | `entering`、`chording`、`pitchKeys`、`accidental` | `setEntering(bool)`，`canToggleChord`，`setChordMode(bool)`，`canWritePitch`，`writePitch({ step: 'C', octave: 4 })`，`writeKey('c')`，`writeRest()`，`writeRhythm()` |
| 时值 | `duration`、`dotted` | `setDuration('quarter')`，`canSetDotted`，`setDotted(bool)`。可用时值见 `allDurations` |
| 音高与删除 | `note?.pitches`、`selectedPitches` | `shiftOctave(1)` 调整输入音区，`setInputAccidental(1)` 预选升号，`setAccidental(1)` 改选中音，`transposePitch(-1)`，`setNotehead('diamond')`，`deleteTone(index)`，`canRemove`，`remove()` |
| 力度和歌词 | `note?.dynamic`、`lyrics` | `canSetDynamic`，`setDynamic('mf')`，`setDynamic()` 清除力度，`setLyrics(['春', '秋'])` 为当前音填写各段歌词 |
| 记号与连线 | `linked`、`selection` | `canSlur`，`toggleSlur()`，`setMark('staccato')`，`setMark('phrase', [], true)` 应用到选段，`getMarks()`，`removeMark(index)` |
| 记谱设置 | `print`、`zoom`、`width` | `getSignature(target?)`，`setSignature('time', '3/4', target?)`，`getBarline` / `setBarline`，`setPrint`，`setZoom`，`setWidth` |
| 其他面板 | `note`、`selection` | `getFingers` / `setFinger`，`getTempo` / `setTempo`，`getAnnotation` / `setAnnotation`，`getTuplets` / `setTuplet` |
| 无谱线 | `symbols`、`symbolCursor`、`symbolCount` | `writeSymbol(name)`，`moveSymbol(position)`，`deleteSymbol('before')` |

选择模式下，`Delete`、退格键和 `editor.remove()` 共用 `selectionDelete` 配置。默认值 `rest` 在原拍位补等时值休止符并选中它。选中某个声部的完整满拍小节时，删除后变为全小节休止。只选中和弦内的一个音时保留其余音。需要连同时值移除时，用 `<NotaEditor selection-delete="remove" />` 或 `useNotaEditor({ selectionDelete: 'remove' })`。录入中退格始终回退，「清空本节」始终留白。

- `state.capabilities` 提供当前音乐选区的操作限制。独立符号和未就绪状态下为 `undefined`。其中 `link`、`tuplet`、`insertGrace` 和 `split` 为 `null` 表示可用，字符串给出不可用原因。只读和工具模式另由界面控制。
- `previewMeasure(bar, action)` 查询插入或删除小节对重复组的影响，`action` 为 `'before'`、`'after'` 或 `'delete'`。有结果时，`affected` 给出受影响的对象 ID，`policies` 给出可选策略。确认后用 `editMeasure(bar, action, at, policy)` 提交。位置或乐谱变化后应重新查询并确认。
- `copyMusic(bar?)` 导出谱内片段，`pasteMusic(clip, after?)` 粘贴。使用 `await editor.cutMusic(write, bar?)` 剪切时，宿主的 `write(clip)` 必须在写入成功后才完成 Promise。失败时抛错，编辑器保留原内容。保存整谱见下文的 `getScoreJSON()`。不依赖 Vue 的用法见[无框架编辑会话](editor.md)。

选中音符后，`writePitch` 修改音高。默认进入连续录入后，它在光标处插入新音。设置 `continuousEntry: 'overwrite'` 时，固定拍号下按时值直接覆盖后音，跨小节会自动拆分并加延音线。开启和弦模式，点击已有音高可移除该音，保留最后一个音。`useNotaEditor({ pitchInput: 'register' })` 默认让实体按键使用键盘音区，`'nearby'` 按相邻音确定音区。修改选区或预选输入状态不会产生新的撤销步骤。批量修改一组音的力度或符头可一次撤销。

## 面板与打开请求

`NotaEditor`、`NotaToolbar`、`NotaKeyboard` 都接收 `panel-mode`。在 Playground 的 NotaEditor 页可直接切换三种模式。

| 值 | 行为 |
| --- | --- |
| `auto`（默认） | 软键盘原位展开，工具栏使用浮窗。调整窗口宽高不会改变已打开的面板布局 |
| `inline` | 在控件所在位置展开，适合题目和小容器 |
| `floating` | 符号、连音组等使用非模态浮窗，可以继续点选音符。谱面设置、调号、拍号、谱号、歌词和帮助使用居中对话框 |

同时使用工具栏和软键盘时，首次打开遵循发起控件的布局。已有面板时，点击另一个控件的快捷位会在原位切换分类。直接点击谱面的谱号、拍号或标记时，默认由工具栏承载，只有软键盘时由软键盘承载。

用 `<NotaEditor v-model:panel-layout="layout" />` 读写浮窗布局，初始值可用 `ref<PanelLayout>({})`。无界面接入可用 `useNotaEditor({ panelLayout, onPanelLayoutChange })` 或读写 `editor.panelLayout`。位置 `position: { x, y }` 与符号浮窗尺寸 `marksSize: { width, height }` 均可选，单位为 CSS 像素。位置在打开浮窗时恢复。由调用方决定是否持久化，布局不进入乐谱、撤销历史和导出文件。

工具栏的非模态浮窗靠近触发按钮打开，优先放在上方。拖动标题栏或聚焦手柄后按方向键移动，按住 Shift 可加大步长。位置限制在浏览器可视区域，关闭再打开时，同一实例会记住手动放置的位置。符号浮窗还可拖动右下角调整宽高，或聚焦右下角后用方向键调整。同一编辑器记住大小，双击手柄或按 Home 恢复默认。软键盘不提供拖动手柄。符号、连音组和新建节拍器速度面板上的图钉可以让面板在应用后继续打开。再次点击图钉恢复自动收起。点返回、关闭或按 Esc 可直接退出。

桌面端可点符号浮窗标题栏的「复制窗口」。新窗口沿用当前分类并错开放置，两个窗口自动固定。每个窗口可分别切换分类、取消固定、移动、缩放或关闭，共享乐谱选区和撤销记录。重新打开时沿用最后一次手动调整的布局。复制本身不覆盖已记住的位置，切回嵌入布局时关闭临时副本。

### 单独使用面板

```vue
<NotaDynamicPanel :editor="editor" />
<NotaArticulationPanel :editor="editor" />
<NotaTimePanel :editor="editor" :target="{ bar: 2 }" />
<NotaPanel :editor="editor" :request="{ kind: 'blanks' }" />
```

从 `@notakit/vue` 导入需要的组件。还提供 `NotaKeyPanel`、`NotaClefPanel`、`NotaTupletPanel` 和 `NotaLyricsPanel`。面板内容按容器宽度布局，可以放进自己的侧栏或对话框。独立面板发出 `close` 时由宿主决定是否收起，便于常驻使用。面板内的表单、当前标签和开关由界面持有，乐谱、选区、输入音区、录入模式和历史由实例共享。

### 接管打开请求

在工具栏、软键盘或可编辑的 `NotaView` 上监听 `@request-tool`，即可接管该组件的面板请求。`NotaEditor` 会把监听传给默认控件和视图。`ToolRequest` 的 `kind` 指示工具类型，谱面点击还可带有 `at`、`bar`、`before`、`staff`、`mark` 等目标信息。把原请求传给面板或命令可以保留曲中的修改位置。省略目标时 `setSignature` 改变谱首设置。

下面的工具栏直接应用中强。点击谱面拍号时，宿主提供自己的拍号按钮。其余请求交给独立面板。

```vue
<script setup lang="ts">
import { ref } from 'vue'
import { NotaPanel, NotaToolbar, NotaView, useNotaEditor, type ToolRequest } from '@notakit/vue'
import '@notakit/vue/style.css'

const editor = useNotaEditor({ source: '[nota time=4/4] C4 D4 E4 F4' })
const request = ref<ToolRequest>()
function open(tool: ToolRequest) {
  request.value = undefined
  if (tool.kind === 'dynamic') editor.setDynamic('mf')
  else request.value = tool
}
function changeTime() {
  if (request.value) editor.setSignature('time', '3/4', request.value)
  request.value = undefined
  editor.focus()
}
</script>

<template>
  <NotaToolbar :editor="editor" @request-tool="open" />
  <NotaView :editor="editor" @request-tool="open" />
  <aside v-if="request">
    <button @click="request = undefined">关闭</button>
    <button v-if="request.kind === 'time'" @click="changeTime">改为 3/4</button>
    <NotaPanel v-else :editor="editor" :request="request" @close="request = undefined" />
  </aside>
</template>
```

需要让自制按钮打开已挂载的官方控件时，调用 `useNotaPanels(editor).open({ kind: 'dynamic' })`，用 `close()` 收起。自制选段面板可在打开时调用 `const release = useNotaPanels(editor).pickRange()`，关闭或卸载时调用 `release()`。每次调用只释放自己的选段请求。只用自制按钮时，直接调用命令即可。

## NotaView 的两种输入

只展示试卷时，可使用下面的轻量入口和样式。它与完整入口共用同一个引擎，视图不挂载键盘或指针监听，也不接收逐音符命中表。混用编辑和展示时引入一次 `@notakit/vue/style.css` 即可。

`source` 与 [renderSvg()](core.md#排版与-svg-渲染) 共用类型 `RenderInput = string | NotaScore`。Vue 的 `source="…"` 传入字面字符串，`:source="…"` 传入表达式的值。组件按值的类型区分输入。

```vue
<script setup lang="ts">
import { NotaView, type NotaScore } from '@notakit/vue/view'
import '@notakit/vue/view.css'

const score: NotaScore = {
  view: 'Staff',
  print: { hide: [] },
  body: { Symbols: [{ id: 1, args: ['presto'] }] },
}
</script>

<template>
  <NotaView source="C4 D4 E4 F4" />
  <NotaView :source="score" />
</template>
```

- **字符串**始终按 NotaScript 解析。谱码变量也可用 `:source="script"` 绑定。
- **对象**可以来自格式转换器，也可以用已就绪的 `editor.getScore()` 获取当前快照。组件只读该对象。响应式对象的嵌套字段变化会触发重排，替换为序列化内容相同的新对象不会重复排版。

`getScoreJSON()` 返回用于[保存和恢复](capabilities.md#保存方式)的整谱 JSON 字符串。展示当前乐谱用 `getScore()`，无需自行序列化。`NotaEditor` 的 `v-model:source` 仍只读写谱码。

展示失败时，`NotaView` 清空谱面并发出 `ready(false)`。谱码语法错误还会通过 `source-error` 提供行列位置。重新传入有效内容后即可恢复。

## 谱式与外观

- `v-model:mode` 可切换五线谱 `staff`、简谱 `jianpu`、简五对照 `mixed`、单线谱 `single` 和无谱线 `symbols`。空白谱可指定初始模式，打开已有内容时以谱码为准。之后可修改绑定值或调用编辑器的 `setMode('mixed')`。
- 前四种视图共用一份乐谱。无谱线编辑独立的 `!symbol(...)` 片段。两种内容分别保留选区和撤销历史，`source` 只返回当前内容。
- 内置切换入口在「谱面设置 → 显示」。宿主已提供切换控件时可传入 `hide-modes`。设置 `v-model:input-mode` 可切换软键盘 `keyboard` 和工具栏 `compact`。
- `theme` 直接传入 CSS 主色，例如 `<NotaEditor theme="#7c3aed" />` 或 `<NotaEditor :theme="brandColor" />`。选中底色和悬停色随主色生成。省略时使用默认蓝色。
- `<NotaView :source="source" mode="jianpu" />` 只改变展示，保留原谱码或乐谱对象。谱面组件的 `mode` 类型为 `Display`，包括前四种视图。无谱线片段由内容自动识别。

## 软键盘快捷位

「符」后有三个快捷位，初始依次为力度、奏法与装饰、反复与跳转。快捷键打开对应面板。实际应用修改时才更新最近使用，单纯浏览或取消保留原顺序。乐谱与无谱线分别记录。

`keyboard-tools` 接收 `KeyboardTool` 数组，固定项按传入顺序靠右排列。只固定一项时前两位显示最近使用，固定两项时第一位显示最近使用。最多可固定三项，省略或传入空数组时三项都轮换。

| 功能 | 可传入的值 |
| --- | --- |
| 力度、奏法与装饰、反复与跳转、速度与表情 | `dynamic`、`playing`、`repeats`、`tempo`，无谱线也支持 |
| 音符、节奏与连线、谱号与小节、和声与歌词 | `notes`、`rhythm`、`bars`、`harmony` |
| 留空与标注、谱表与声部、歌词、连音组、指法 | `blanks`、`voices`、`lyrics`、`tuplet`、`finger` |

## 行内记号与打印

短谱可用 `<NotaView inline source="!symbol(presto)" />`。无谱线片段中，速度词字号为 12 个谱面单位，Bravura 音乐字形为 24 个单位。文字和力度共用基线，位于行框中轴下方 3 个单位。常规行框高 19.2 个单位，谱号和长符干可能撑高视框。

需要随正文字号缩放时，将 SVG 的 `viewBox.width / 12` 和 `viewBox.height / 12` 分别作为 CSS 宽、高的 em 数值，按行中线对齐。统一缩放比例可以保持每个独立片段的字号一致。

组件的 `width` 以 pt 为单位，提供排版可用空间，短谱可以按自然宽度显示。连续排版时，谱首的 `width=150mm` 或「指定宽度」设置会固定印刷宽度，优先于组件的 `width`。两个组件的 `layout` 事件均返回 `LayoutSize`，包括可用宽度 `availableWidthPt`、所需宽度 `requiredWidthPt` 和超出量 `overflowPt`。超宽时还会返回 `overflowMessage`，按 0.1 mm 向上取整显示超出量。有定位数据时会标明最宽页的谱行及小节范围，便于调整栏宽或分行。

在「谱面设置 → 显示 → 分页」选择纸张、方向与四边页边距。在「字体」中按用途调整字体，支持单项和全部恢复。两类设置均随谱保存并支持撤销。

```ts
editor.setPrint({
  paper: 'A5',
  landscape: true,
  margins: ['10mm', '12mm', '10mm', '18mm'],
  fonts: {
    ...editor.state.print.fonts,
    title: { family: 'KaiTi, serif', size: '24pt', bold: true },
    lyric: { size: '12pt' },
  },
})
```

预设纸张与[谱码写法](music-syntax.md#字体与页面)一致。自定义纸张用 `paper: { Custom: ['160mm', '240mm'] }`。页边距依次为上、右、下、左。用 `editor.setPrint({ paper: undefined })` 清除纸张、方向和页边距并切回连续模式。宿主仅需临时连续排版时用 `layoutOptions.pagination`。传入 `fonts` 会替换整组字体，用 `fonts: {}` 清空。

## 分页预览与导出

引擎按完整谱行分页，遇到 `!pageBreak` 会提前结束当前页。选好纸张后，调整容器宽度或切换页面排列只会改变屏幕上的预览，打印时仍按原稿分页。

例如，下面的视图把两张纸并排显示，并在纸外标出页码。省略 `page-arrangement` 时，`NotaView` 默认纵向排列。

```vue
<NotaView ref="view" :editor="editor" page-arrangement="spread" show-page-numbers show-breaks />
```

| NotaView 属性 | 用途 |
| --- | --- |
| `pageArrangement` | 有纸张设置时，选 `vertical` 纵排、`horizontal` 横排或 `spread` 双页并排 |
| `showPageNumbers` | 在纸外显示页码，字号不随谱面缩放。连续模式下不显示 |
| `showBreaks` | 在可编辑谱面标出手动换行和分页，方便点选修改 |
| `scrollPastEnds` | 在编辑区首尾各留半个视口的滚动空间，方便把首行或末行移到视口中间 |

通过组件引用读取 `currentPage`、`pageCount` 和 `pageRange`。双页能完整并排显示时，`pageRange` 的 `first` 和 `last` 表示这一对页码，放大到只能容纳单页时二者相同。用 `goToPage(2)` 跳到第二页。若要围绕指针缩放，调用 `zoomAt(percent, clientX, clientY)`。这个方法只在可编辑且没有显式传入 `zoom` 的视图中生效。

手动断行的位置记在前一小节上。用 `editor.getMeasure(index)?.breakAfter` 读取，用 `editor.setMeasureBreak(index, 'line')` 换行、`'page'` 换页或 `'auto'` 恢复自动排版。这里的 `index` 从 0 开始。调用 `editor.selectBreak(index)` 后，`editor.state.selectedBreak` 会指向该小节，调用 `editor.remove()` 即可移除标记，操作可以撤销。

### 导出整谱或单页

等当前谱面发出 `ready(true)` 后，再通过组件引用调用异步导出方法。

- `NotaEditor` 和 `NotaView` 都提供 `exportSvg()`，多页乐谱会纵向拼成一张长图。
- 只需要其中一页时，在 `NotaView` 上调用 `await view.value.exportPageSvg(2)`。页码应为 1 到 `pageCount` 之间的整数，否则会抛出 `RangeError`。

预览页码和手动换行、分页的编辑标记都不会出现在 SVG 或打印件中。打印前等所有谱面和字体加载完成，移除宿主额外的内外边距，并关闭浏览器页眉页脚。组件按单页尺寸生成打印样式，中文字符仍使用设备字体，跨设备打印时请保持相同的中文字体环境。

## 播放光标与录入试听

`NotaView`、`NotaEditor` 均支持可选的 `playback?: PlaybackPosition | null` 与 `followPlayback?: boolean`。前者传入时间轴的一个 anchors 成员，null 隐藏光标。省略此属性时不启用定位。后者控制是否随光标滚动。一个状态对象可以驱动多个视图，指示线与当前选区各自独立。

在 editor.ready 后使用 `editor.getPlaybackTimeline()` 直接读取 WASM 会话的时间轴，`editor.getPlaybackTarget()` 查询选中音或选中小节。用 `editor.onPlayback(listener)` 订阅 change、preview、dispose 事件，返回解绑函数。preview 包含 event、tones 和可选的目标 note，tones 已在 Rust 中解析到实际音高。撤销、重做和替换文档不触发试听。

[可选播放器接入示例](audio.md) 演示如何绑定编辑会话、开启试听和使用多个视图。独立谱源可从 `@notakit/vue/view` 或 `@notakit/vue` 导入 `buildPlaybackTimeline`，无需另装 Core。只读视图单独使用时不会创建音频上下文。
