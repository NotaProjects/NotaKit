# 播放与录入试听

想先听听效果，可以在 [Playground](playground.md#播放与录入试听) 里选「钢琴小品」，打开「播放与试听」。先听两手合奏时的倚音、渐强弱和速度变化，再展开「声部混音」，分别听左手和右手。控件的实现见 [PlaybackDemo.vue](../src/playground/demos/PlaybackDemo.vue)。

`@notakit/audio` 用 Web Audio 播放随包分发的钢琴采样，不依赖 Vue 或后端。如果只展示或编辑乐谱，默认组件不会加载播放器和音色，也不会创建 `AudioContext`。

## 安装

在仓库中运行 `pnpm pack:audio` 生成音频包，再根据乐谱来源选择接入方式。需要本机资源库或外部音源时，用 `pnpm pack:audio-resources`、`pnpm pack:polyphone` 分别打包。标签构建会为三个包分别上传同版本的 GitHub Actions 构件。

- **已有 Vue 编辑器**　直接[绑定编辑会话](#绑定编辑器与多个视图)，播放器就能沿用当前选区和事件 ID。
- **只有谱码或 NotaScore**　用 `@notakit/core` 生成时间轴。项目已使用 Vue 包时，也可以直接用它提供的同名函数。

需要自行构建 Core 或 Vue 包时，先运行 `pnpm engine`，然后运行 `pnpm pack:core` 或 `pnpm pack:vue`。把 `.generated/` 中需要的安装包复制到接入项目，逐个执行 `pnpm add ./实际包名.tgz`。音频包自带类型声明，推荐在 Vite 中使用 ESM 入口。

## 不挂载组件

```ts
import { buildPlaybackTimeline } from '@notakit/core'
import { createPlayer, timeAt } from '@notakit/audio'

const score = '[nota time=2/4] |: !tempo(96) C4 D4 | <E4 G4>/2 :|'
const timeline = await buildPlaybackTimeline(score) // 同样可传入 NotaScore
const player = createPlayer({ volume: 0.75, onError: console.error })
player.load(timeline)
const off = player.subscribe(({ status, position, duration, cursor }) => {
  console.log(status, position, duration, cursor?.bar, cursor?.occurrence)
})
const second = timeAt(timeline, { bar: 1, occurrence: 2 })
player.setLoop({ from: 0, to: second })
document.querySelector('button')!.addEventListener('click', () => {
  void player.play().catch(console.error)
})
// 宿主销毁时调用 off() 和 player.dispose()
```

`buildPlaybackTimeline` 在浏览器和 Node.js 中均可调用。浏览器只需初始化 WASM，无需排版、字体或 DOM。已经使用 Vue 时，可从 `@notakit/vue` 或 `@notakit/vue/view` 导入同名函数。使用同一个包入口可以复用引擎，同时安装并调用两个独立构建的包会各自初始化 WASM。绑定编辑器时直接使用会话，避免重新解析导致事件 ID 变化。

## 绑定编辑器与多个视图

```vue
<script setup lang="ts">
import { shallowRef, onUnmounted } from 'vue'
import { NotaView, NotaKeyboard, useNotaEditor } from '@notakit/vue'
import '@notakit/vue/style.css'
import { createPlayer } from '@notakit/audio'

const editor = useNotaEditor({ source: '[nota time=2/4] C4 D4 | E4/2' })
const player = createPlayer({ onError: console.error })
player.bindEditor(editor, { enabled: true, chord: true, duration: 0.3, volume: 0.7 })
const state = shallowRef(player.state)
const off = player.subscribe(s => { state.value = s })
onUnmounted(() => { off(); player.dispose() })
</script>

<template>
  <button :disabled="!editor.ready" @click="player.playSelection()">从选中处播放</button>
  <button @click="player.pause()">暂停</button>
  <button @click="player.play()">继续</button>
  <button @click="player.stop()">停止</button>
  <NotaView :editor="editor" :playback="state.cursor" follow-playback />
  <NotaKeyboard :editor="editor" />
  <NotaView :editor="editor" readonly mode="jianpu" :playback="state.cursor" />
</template>
```

如果使用默认的 `NotaEditor`，等组件挂载后从 `ref.value.editor` 取得编辑实例，调用一次 `bindEditor` 即可。多个视图可以共用同一个播放位置，通常只给主视图设置 `follow-playback`，这样其他视图就能停在你想看的地方。

只读谱面也能显示播放光标，例如 `<NotaView :source="score" :playback="state.cursor" />`。省略 `playback` 时，只读视图无需接收命中表。传入 `null` 可以保留定位能力，暂时隐藏光标。

光标绘制在屏幕的 HTML 层，颜色由 CSS 变量 `--nk-playhead` 控制。它不会出现在 SVG 或打印件中，也不影响选区和撤销历史。

## 播放器 API

所有时间参数以原谱秒数表示。速度倍率只改变实际播放速度。音量取 0 到 1。

| 接口 | 行为 |
| --- | --- |
| `createPlayer(options?)` | 懒加载。选项包括 volume、metronome、metronomeVolume、instrument、context、destination、onError |
| `load(timeline)` | 停止当前演奏、解除编辑绑定、清除循环和声部设置，切换到指定时间轴 |
| `bindEditor(editor, previewOptions?)` | 返回解绑函数。会话被修改、撤销、重做、换谱或卸载时立即停止。下一次访问 timeline、播放或定位会从当前会话重新生成时间轴 |
| `timeline` | 获取当前演奏数据和 warnings。绑定会话时等待 editor.ready 再读取，编辑中无须每次按键都生成整曲 |
| `prepare()` | 可在点击启用时提前唤醒上下文并加载当前曲目需要的音高。加载失败可重试 |
| `play(target?)` | 返回 Promise。无参数从当前位置播放，到曲末后再按从头开始。target 接受秒数、`{ bar: 3, occurrence: 2 }` 或 `{ event: id }` |
| `playSelection()` | 从选中音或选中的小节起播，未选中从曲首开始。默认取该位置第一次出现 |
| `pause()`、`stop()` | 暂停保留位置，停止回零。两者都取消预排节点和等待中的起播 |
| `seek(target)`、`timeAt(timeline, target)` | 定位或查询原谱秒数。bar 和 occurrence 从 1 开始，event 是模型 ID。找不到位置会抛错 |
| `setLoop({ from, to })` | 循环半开区间，至少 0.05 秒。传 null 关闭。主动定位到区间外会关闭循环 |
| `setRate(1.25)`、`setMetronome(true)`、`setVolume(0.6)` | 速度范围 0.25 到 4。节拍器和钢琴共用音频时钟 |
| `render({ metronome: true, metronomeMode: 'strong' })` | 仅本次导出的预备拍和全程节拍器使用该模式。默认 `meter` 按拍号，`strong` 全强，`weak` 全弱。正常播放始终按拍号 |
| `setCountIn(1)`、`setMetronomeVolume(0.8)` | 预备拍可选 0、1 或 2 小节，默认 0。沿用起播小节的完整拍组和起播时的速度。预备拍和全程节拍器共用音量，范围 0 到 1 |
| `render({ range, voice, countIn, metronome, metronomeMode, signal }?)` | 返回 `Promise<AudioBuffer>`，44.1 kHz 双声道。默认全曲，沿用播放器音色、速度和混音。range 为原速秒数区间 `{ from, to }`，voice 为声部 ID。可单独指定预备拍和节拍器，不改变播放位置 |
| `setVoice(id, { volume, mute, solo })` | id 取 timeline.voices。可单独改一项。支持多声部独奏，静音优先 |
| `state`、`subscribe(listener)` | 立即提供快照，随后发布 status、position、duration、rate、loop 和 cursor。状态为 stopped、loading、playing、paused。返回取消订阅函数。绑定后首次生成时间轴前 duration 为 0 |
| `setPreview(options)` | enabled 默认 false，chord 默认 false，duration 默认 0.32 秒，最大 10 秒，volume 默认 0.8 |
| `previewTones(tones, note?)` | 直接试听已解析的 PlaybackTone 数组。默认取指定单音或首音。播放中和起播加载中忽略试听，等待采样时只保留最近一次请求，超过 500 毫秒即丢弃 |
| `dispose()` | 终止加载和发声，解除订阅、断开节点、释放采样。只关闭播放器自己创建的 AudioContext |

浏览器通常需要用户操作才能启用音频。请在点击或按键回调里直接调用 `play()` 或 `prepare()`，把耗时的异步操作放在后面。这两个方法返回的 Promise 由调用方处理，异步调度和试听期间的错误则通过 `onError` 报告。

切换独立谱源时，先用 `stop()` 停止当前演奏，再生成新的时间轴并交给 `load()`。

## 自定义音源与本地部署

节奏使用 MS Basic 的 Clap 拍手采样，节拍器使用同库的高、低木鱼采样。分发音频包或含这些采样的录音时请保留 `licenses/MS-Basic.txt` 中的署名、致谢和 MIT 许可。

默认钢琴音色来自 Frank Wen 的 FluidR3 GM Acoustic Grand Piano，由 Benjamin Gleitzman 的 [midi-js-soundfonts](https://github.com/gleitz/midi-js-soundfonts) 预渲染，采用 [CC BY 3.0 US](https://creativecommons.org/licenses/by/3.0/us/) 许可。包中只改了原始文件名，播放时才对解码副本调整增益，并对长音尾部做交叉淡化。

- **部署默认音色**　构建器需要支持 Vite 的 `?url` 动态导入。部署时请带上构建后的静态资源和 `licenses/FluidR3.txt`，无需外部 CDN。离线应用可以提前缓存音色文件。
- **指定本地文件**　用 `createPlayer({ instrument: fluidPiano('/assets/piano.txt') })` 加载同格式文件。包内资源也可以从 `@notakit/audio/piano` 取得。每个播放器只请求一次音色库，按音高缓存的解码结果可供播放和录入试听共用。
- **接入其他音源**　实现 `Instrument.prepare(ctx, tones)`、`create(ctx, sound)` 和可选的 `dispose()`。`create` 应返回尚未启动和连接的 `AudioScheduledSourceNode`，由播放器负责包络、混音、调度和取消。传入 `destination` 时，请同时提供它所属的 `context`。

## 多乐器与本机资源

时间轴的 `voices[].instrument` 是声部实际使用的乐器标识，已处理分部继承。宿主可通过 `instruments` 读取乐器目录，用 `matchPreset(id, bank.presets)` 从 General MIDI 音源查找 bank 0 中的对应预设。未匹配时返回 `undefined`，宿主可指定其他映射或沿用内置声音。

默认使用内置钢琴、拍手和节拍器。通过 `player.setInstrument(voiceId, instrument)` 给声部分配音源，省略第二个参数恢复内置。切换音源时暂停当前播放。编辑器试听使用被选音符所属的声部。混音、循环和离线导出沿用同一组路由。换谱会清除声部分配。借用的音源由宿主在完成播放与导出后释放。

`player.setMetronomeSound('woodblock')` 和 `player.setMetronomeSound('clap')` 分别使用高低木鱼和拍手。第三方音色用 `player.setMetronomeSound({ instrument, strong: 76, weak: 77 })`，两个 MIDI 键均为 0 至 127。调用 `player.auditionMetronome()` 可试听两拍。正常播放按拍号区分强弱，导出可以单独指定模式。

`SoundEngine.open(entry, files)` 返回具有 presets、instrument 和 dispose 的 SoundBank。宿主可按文件格式注入不同引擎。基础包不依赖存储或 Polyphone。可选包 `@notakit/audio-resources` 管理浏览器中的音源，`@notakit/polyphone` 提供 GPL-3.0-or-later 的 Worker 实现。

## 演奏范围

**拍位和反复**　Rust 根据 Timing 中的拍位和时长展开反复、房号与跳转，遇到小节内的 Fine 或 To Coda 时，会在标记所在的位置截断。跨谱表的音符仍按原声部计时。每个小节按已写得最长的声部推进，有拍号的空小节则按整小节计算。遇到未定时长、缺拍或重复来源异常，先查看 `warnings`。如果无法继续定位，播放器会抛出错误。

**速度和奏法**　默认速度为每分钟 90 个四分音符。时间轴会处理曲中定速、附点速度单位、变拍、转调、弱起和拍组，也会反映力度、重音、顿音、八度线、琶音和震音。以下几种记号值得单独留意。

- 速度术语取代表值，渐强和渐弱按各音的起音位置插值。
- 倚音从主音两端借用时长，延音则按相邻单音的 ID 合并。
- 原位重复沿用来源音高和奏法，速度取重复位置当时的全谱速度。

**音色**　普通旋律使用钢琴，节奏事件、单线原谱和打击乐谱表使用拍手声。曲中切换打击乐谱号时，同一谱表的声部会在对应拍位一起切换。单纯改变显示模式不会改变音高。

超出钢琴 88 键范围的音会用最近的端点采样变速播放。长音靠尾部循环和衰减近似，采样没有真实踏板共鸣或多力度分层。

**仅在谱面保留的内容**　自由速度伸缩、延长号、换气、踏板、滑音和部分装饰音会列入 `warnings`。文字表情、弓法和歌词也不会驱动合成。独立符号谱没有演奏时间轴。

播放光标跟随已绘制的事件和空位，隐藏内容没有独立坐标。若浏览器冻结后台页面，播放可能中断。
