# Nota Studio

[Nota Studio](https://visotc.github.io/NotaKit/studio/) 是用 NotaKit 搭建的 Vue 3 制谱工作台。可以直接打开本地乐谱编辑、试听和打印，也可以从[示例代码](#如何阅读)了解怎样把组件组合成完整应用。

Studio 与首页、Playground 共用构建工具和版本号，单独安装组件包时不会带上工作台。

## 在仓库中运行

先按[根目录说明](../README.md)安装依赖并准备制谱引擎。在仓库根目录运行 `pnpm dev`，打开终端给出的网址下的 `/studio/`。运行 `pnpm build` 会同时生成 `dist/studio/index.html` 和其他页面。

### 安装和离线使用

运行 `pnpm build` 后用 `pnpm preview` 预览，或将构建结果部署到 HTTPS 站点。首次联网访问 Studio，等「帮助」菜单底部显示「已支持离线使用」，就能断网重新打开工作台。支持应用内安装的浏览器会在欢迎页和「帮助」菜单显示「安装 Nota Studio」，也可使用浏览器的安装菜单。首次成功写入乐谱文件时，若浏览器允许安装，工作台会在右下角提醒一次。同一浏览器保留本站数据期间不会重复提醒。取消保存、导出、仅请求下载和自动恢复均不触发提醒。支持文件关联的平台还可以用安装后的应用打开 `.notascore` 和 `.nota`。

只有 `studio/` 注册 Service Worker，开发服务器不注册。[构建插件](pwa/build.ts) 从 Studio 入口收集依赖，包括制谱引擎、字体、示例、转换器和钢琴采样。[离线缓存](pwa/worker.js) 只包含构建产物，更新下载完成后，关闭所有 Studio 窗口再打开即可使用新版。

## 如何阅读

每份乐谱只创建一个编辑会话。想了解各个控件怎样共享选区和修改记录，可以从 [App.vue](src/App.vue) 看起。这里还负责菜单、全屏、键盘焦点、打印和工具请求。

| 想了解的操作 | 入口 | 公开接口 |
| --- | --- | --- |
| 共享会话、选区、谱表和布局偏好 | [workspace.ts](src/composables/workspace.ts) | `useNotaEditor`、`useNotaPanels` |
| 选音、拖动、连续录入、翻页 | [App.vue](src/App.vue) | `NotaView`、`goToPage`、`revealSelection` |
| 改下一音或选区的时值 | [Toolbar.vue](src/components/editing/Toolbar.vue)、[Lengths.vue](src/components/editing/Lengths.vue) | `state.entering`、`setDuration` |
| 应用符号、展开专业控件 | [Palette.vue](src/components/editing/Palette.vue) | `NotaGlyph`、`setMark`、`NotaPanelHost` |
| 选取和弦内音、批改选段 | [Inspector.vue](src/components/editing/Inspector.vue) | `state.tone`、`state.selectedNotes`、`setFinger`、`setNotehead` |
| 打开文件、保存、另存为和未保存提醒 | [scoreFile.ts](src/composables/scoreFile.ts) | `onDocumentChange`、`getScoreJSON`、`replaceScore` |
| 平台快捷键提示 | [StudioHelp.vue](src/components/StudioHelp.vue) | `shortcuts.command`、`shortcuts.shifted` |
| 文件交换与转换诊断 | [files.ts](src/services/files.ts)、[Transfer.vue](src/components/files/Transfer.vue) | `getScore`、`replaceScore`、`@notakit/formats` |
| 播放、录入试听和分声部混音 | [playback.ts](src/composables/playback.ts) | `@notakit/audio`、`bindEditor`、`NotaView` 的 playback 属性 |

## 录入和选音

先在「排版 → 页面设置」中选好谱式，点一下谱面，再按 `N` 进入录入模式。

| 要做的事 | 按键 |
| --- | --- |
| 按音名或简谱唱名录入 | `A–G` 或 `1–7` |
| 输入休止符或节奏音符 | `0` 或 `X` |
| 给选中音叠加和弦音 | `Shift` 加音名 |
| 向左或向右扩选 | `Shift` 加左右方向键 |
| 查找拍数问题 | `F8` |
| 退出录入 | `Esc` |

左侧符号库和浮动面板共用 `onSymbolContextMenu` 处理右键收藏。「常用」列表只属于工作区偏好。

例如搜索「罗马数字」会从 `markCatalog` 找到「和声与歌词」分类和 `roman`。左栏通过 `useNotaPanels(editor).open({ kind: 'marks', category: '和声与歌词', markName: 'roman', singleCategory: true })` 打开独立分类并预选表单，用户选好级数后再应用。「全部符号」省略 `singleCategory`，保留分类栏。更多接口见[工作台集成](../docs/vue.md#制谱工作台集成)。

## 画布与专注模式

第一次打开分页乐谱时，Studio 会把纸张从左到右铺开。想临时改成竖排或双页并排，用「视图」菜单即可。若希望每次都按同一种方式打开，到「排版 → 页面设置 → 页面与谱式 → 默认预览」固定排列方式，也可以选择沿用上次视图。这个偏好只保存在本机，不会改变分页、撤销历史或打印结果。

### 翻页和缩放

横排时，工作台按一页的宽度适配窗口。双页并排时，工作台会尽量同时放下两页，翻页时也会一起翻。放大到窗口装不下两页时，就改为一次翻一页。开发时可以读取 `pageRange` 的 `first` 和 `last` 了解当前翻页范围，页码从 1 开始。

纸外的页码在横排时靠左上方，竖排时靠左侧，双页时分列两侧。缩放时，两张纸之间的 9 pt 间距随纸张一起变化，页码字号保持不变。预览间距和页码都不会出现在打印件或导出的谱图里。

用触控板捏合或按住 Ctrl 滚动滚轮，可以围绕指针所在位置缩放。想把屏幕留给乐谱，按 F9 进入专注模式，再按 F9、Esc 或点右上角的关闭按钮即可退出。浏览器全屏可以单独切换。

### 手动换行和分页

点右小节线，在属性面板的「本节后」选择自动、换行或分页，也可以选中音符后从「排版」菜单插入。行末的回车箭头表示手动换行，断开的纸张表示手动分页，自动排版的位置没有标记。

要恢复自动排版，点选标记后按 Delete 或退格键即可，乐谱内容会保留。右键点标记还可以切换类型。Studio 默认显示这些标记，可以从「视图 → 换行与分页标记」隐藏。进入专注模式、打印或导出时，标记会自动隐藏。

工作台使用的 `pageArrangement`、`showPageNumbers`、`showBreaks`、`zoomAt()` 和手动换行命令见 [Vue 分页预览与导出](../docs/vue.md#分页预览与导出)。

## 播放与试听

点一下谱面，按空格即可播放或暂停。想从选中处听起，用 Shift 加空格。设置循环时，工作台会按实际演奏顺序重复选中的小节。

- 点工具栏最右侧的速度百分比，可以调整速度、音量和光标跟随。开启跟随后，横排和双页视图会自动翻页。放大到纸张比窗口宽时，视图会在光标接近边缘时平移，尽量让光标回到窗口左侧约三分之一处，最多移到当前纸张边缘。想一边听一边翻看其他页，可以关闭跟随。
- 想单听一个声部，在「结构」面板点该声部的 S，点 M 则将它静音。
- 底栏的「试听」默认关闭。打开后，点音、录入或拖动音符时就能听到音高，钢琴采样会按需加载。

修改乐谱会停止播放，播放位置和混音设置不会随谱保存。需要在其他软件里继续处理演奏数据时，可以导出多轨 MIDI。

## 本地文件

在[欢迎页](src/components/files/Welcome.vue)选好谱式就能开始录入，也可以新建带标题的乐谱、打开示例或拖入本地文件。浏览器后退、左上角的返回按钮和「文件 → 关闭乐谱」都能回到欢迎页。离开或切换乐谱前，Studio 会检查有没有尚未保存的修改。

如果已经在编辑一份乐谱，拖入另一份文件会请求[新窗口](src/services/dropWindow.ts)，这样原窗口的修改和撤销记录都能保留。两个窗口只在内存中传递文件和可用的句柄。若浏览器拦截了弹窗，点「在新窗口打开」重试即可。要在当前窗口换谱，用「文件 → 打开乐谱」。

从 [Playground](../docs/playground.md#在-studio-中继续编辑) 点「在 Studio 中继续编辑」时，工作台会在新窗口打开当前乐谱。两个窗口的编辑互不影响，第一次保存时请为乐谱选择文件位置。

### 保存和另存为

Studio 直接编辑 NotaScore，新建乐谱默认保存为带版本号的 UTF-8 JSON 文件（`.notascore`）。用 ⌘S 或 Ctrl+S 保存，用 ⇧⌘S 或 Ctrl+Shift+S 另存为。

- 浏览器支持系统文件选择器、已获得写入权限且来源格式支持写回时，可以按原格式保存。如果磁盘上的文件大小或修改时间有变化，Studio 会提示另存。
- 导入的乐谱、读取时有转换警告的文件，以及未封装的 JSON 和谱码，都需要另选文件保存。没有关联可写文件时，「保存」菜单会置灰，按保存快捷键会直接打开「另存为」，可以先选格式再选位置。
- 浏览器不支持系统文件选择器时，用文件选择框打开乐谱，通过下载副本保存。

### 自动恢复

默认开启。所有 Studio 窗口共用一份恢复记录，最后修改的乐谱会覆盖前一份。仅切换窗口、查看示例或新建空白谱不会覆盖记录。刷新、误关窗口后，可在欢迎页点「恢复上次修改」下的曲名，打开一份未保存的副本。首次保存需要另选位置。

[自动恢复](src/composables/recovery.ts) 在当前浏览器的 IndexedDB 中保存完整的 NotaScore，不含撤销历史或原文件句柄。成功写入文件、撤销到保存点或在工作台内明确放弃修改时，Studio 只清除对应的记录。通过下载保存副本时，浏览器无法确认文件已写入，恢复记录会保留。可在欢迎页单独丢弃记录，或在「文件 → 工作台设置」中关闭自动恢复并清除记录。

浏览器清理站点数据时会删除恢复记录，意外中断前的最后几次输入也可能来不及写入。重要的乐谱请及时保存到文件。

### 示例和最近打开

欢迎页和「文件 → 打开示例」共用[示例乐谱](src/components/files/Examples.vue)。除《溪边小曲》外，莫扎特《小星星变奏曲》展示双谱表与钢琴变奏写作，德沃夏克《柏树》第五首展示四个分部、七个声部和反复演奏。两份电子谱的来源及许可见[第三方说明](../THIRD_PARTY.md)。四重奏的简短预览只展示开头四小节，打开时直接载入完整的 [NotaScore](src/examples/cypresses-5.notascore)。

欢迎页单按 N、O、I 分别新建、打开、导入。在工作台使用 ⌘N、⌘O、⌘I（其他平台用 Ctrl）。部分浏览器会优先使用新建窗口的快捷键，此时可通过「文件 → 新建乐谱」操作。进入谱面后单按 N 仍会切换录入模式。

支持系统文件选择器时，[最近打开](src/composables/recentFiles.ts) 在 IndexedDB 中按使用顺序保留最多 8 个文件句柄。列表从句柄显示文件名，点击时才向浏览器请求读取权限，重新读取磁盘上的文件并执行同一套转换检查。导入副本和内置示例不进入列表，另存到磁盘后才会记录。移除记录或清空列表不会删除文件，也不影响自动恢复。工作区和试听偏好另存于本机。

## 文件交换

从「文件 → 导入乐谱」可以打开 MusicXML、MXL、ABC、番茄简谱、JP-Word、NotaScript 和 NotaScore。工作台会按需加载转换器，遇到警告时可以先核对相关小节，再决定是否继续。

默认导出格式为 MusicXML。若要把谱图插入文档，选择矢量图后可以导出整谱长图，也可以只取指定的一页。两种方式分别调用 `NotaView.exportSvg()` 和 `exportPageSvg(页码)`，打印时仍按原稿分页。

在「文件 → 导入乐谱」中可以直接粘贴 NotaScript，按 ⌘Enter 或 Ctrl+Enter 导入为一份未保存的新谱。导出时选择 NotaScript，可以复制谱码或下载 `.nota` 文件。若浏览器禁止写入剪贴板，Studio 会选中整段谱码，方便手动复制。Studio 没有接入任何 AI 服务。

## 独立使用

可以把 `studio/` 和共享谱例目录 `src/examples/` 保持相对路径复制到标准 Vue 3 + TypeScript + Vite 工程中，并保留示例署名和许可。保留工程的 Vue 插件配置，安装 Vue 3.5、`@lucide/vue` 和同一版本的 `@notakit/vue`、`@notakit/formats`、`@notakit/audio`。本仓库可用 `pnpm pack:vue`、`pnpm pack:formats` 和 `pnpm pack:audio` 生成本地安装包，安装时使用对应的 tgz 文件。

仓库的 Vite alias 和 TypeScript paths 仅用于联调公开入口。独立项目直接解析安装包，保留 `main.ts` 中的 `@notakit/vue/style.css`。如果单独部署，按站点结构调整首页和 Playground 的链接。

如需保留安装和离线能力，按[根目录 Vite 配置](../vite.config.ts)把 `studio/index.html` 设为构建入口，并在插件列表中加入 `studioPwa()`。保留 `studio/` 子目录和相对资源路径，便于部署到不同站点前缀。
