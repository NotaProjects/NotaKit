# NotaCore 乐谱引擎

NotaCore 是用 Rust 编写的乐谱引擎。它以 [NotaScore](score-model.md) 表示音乐内容，按各声部的实际拍位计算节奏。编辑器用它维护选区、撤销和重做。独立包 `@notakit/core` 提供以下接口，在浏览器和 Node.js 中都能使用，无需 Vue 或编辑会话。

| 要做的事 | 接口 | 结果 |
| --- | --- | --- |
| [读写谱码](#乐谱解析与写入) | `parseScript`、`writeScript` | NotaScore 或 [NotaScript](music-syntax.md) 文本 |
| [检查结构和节拍](#乐谱校验与计拍) | `validateScript`、`validateScore` | 错误位置或节拍问题列表 |
| [排版出图](#排版与-svg-渲染) | `renderSvg` | SVG 字符串 |
| [计算演奏顺序和时长](#演奏时间轴) | `buildPlaybackTimeline` | 供播放器或 MIDI 导出使用的时间轴 |

已有 NotaScore 时，可以直接校验、排版或生成时间轴。三项操作彼此独立，也都不要求乐谱能写回 NotaScript。[可选格式包](formats.md) 可将 MusicXML / MXL、ABC、番茄简谱和 JPWABC 转成 NotaScore。

## 安装与初始化

从 GitHub Actions 的 Playground 工作流下载并解压 `notakit-core-*` 构件，或按 [README](../README.md#运行) 构建引擎后运行 `pnpm pack:core`。在接入项目中按实际文件名安装。

```sh
pnpm add ./notakit-core-0.1.0.tgz
```

包版本取自当前提交的[发布标签](../README.md#自动构建)。没有版本标签时使用 Alpha 开发版号，未提交的改动不会改变版本号。

浏览器使用 Vite，Node.js 使用 ESM。首次调用异步接口时自动加载 WebAssembly，也可提前调用 `await loadEngine()`。同一环境内的并发调用共用初始化结果。Node.js 从包内读取 WASM，无需网络、Rust 或浏览器驱动。

## 独立读写与校验

### 乐谱解析与写入

```ts
import { parseScript, writeScript } from '@notakit/core'

const score = await parseScript('[nota time=2/4] C4 D4 | E4/2')
score.title = '练习'
console.log(await writeScript(score))
```

- `parseScript` 返回 NotaScore。谱码错误抛出 `SourceError`，行列从 1 开始，`offset` 是从 0 开始的 UTF-16 偏移，可用于选中文本。
- `writeScript` 重新生成规范谱码，保留音乐内容。输入中的空白、临时标签、对象 ID 和编辑历史不随谱码保存。遇到不支持的数据会报错。

### 乐谱校验与计拍

`validateScript` 检查谱码，`validateScore` 检查结构化乐谱。以一个少了一拍的 2/4 小节为例，谱码可以解析，检查结果会在 `issues` 中指出缺拍。

```ts
import { validateScript } from '@notakit/core'

const report = await validateScript('[nota time=2/4] C4 | E4/2')
if (!report.valid) {
  console.log(report.error.line, report.error.column, report.error.message)
} else {
  for (const issue of report.issues) console.log(issue.bar, issue.message)
}
```

- `valid: false` 表示解析或结构校验失败。谱码错误可带行列和偏移，模型错误可读取 `error.message`。引擎加载失败会抛出异常。
- `valid: true` 表示结构校验通过。缺拍、超拍和未满连音等问题列在 `issues` 中。`bar` 是从 1 起的小节序号，`measure` 和 `voice` 是模型 ID。
- 接入 AI 时提供[精简语法](ai-notascript.md)和校验结果即可。模型校验不保证所有字段都可以转成谱码，需要保存文本时仍应检查 `writeScript` 的结果。

## 排版与 SVG 渲染

`renderSvg` 按拍位对齐各声部，分行后绘制谱面。浏览器渲染使用 DOM、Canvas 和字体测量，请在 `document.body` 就绪后调用。具体规则见[排版原理](layout.md)。

```ts
import { renderSvg, type NotaScore } from '@notakit/core'

const score: NotaScore = {
  view: 'Staff',
  print: { hide: [] },
  body: { Symbols: [{ id: 1, args: ['presto'] }] },
}
const symbol = await renderSvg(score)
const melody = await renderSvg('C4 D4 E4 F4 | G4 G4 C5/2', {
  mode: 'jianpu',
  width: 360,
})
```

`renderSvg()` 和 [NotaView 的 source](vue.md#notaview-的两种输入) 共用输入类型 `RenderInput = string | NotaScore`。字符串始终按 NotaScript 解析。编辑器就绪后可直接调用 `renderSvg(editor.getScore())`，格式转换器返回的 NotaScore 对象也可直接传入。TypeScript 声明描述顶层结构，Rust 校验音乐内部的标识、时值和引用。

乐谱的 `print.fonts`、`paper`、`landscape` 和 `margins` 也可在[谱首指定](music-syntax.md#字体与页面)。自定义字体只保存名称，浏览器需要能访问相应字体。Node 使用内置字形度量，外部字体的实际字宽可能有差异。导出 SVG 只嵌入内置字体。

在 Node 中读取整谱 JSON 文件时，先解析成对象再渲染。

```js
import { readFile, writeFile } from 'node:fs/promises'
import { renderSvg } from '@notakit/core'

const score = JSON.parse(await readFile('score.json', 'utf8'))
await writeFile('score.svg', await renderSvg(score))
```

若时值分数的整数超出 JavaScript 安全整数范围，`JSON.parse()` 可能损失精度。需保留原始精度时可用[命令行](#命令行)的 `nota-svg --json` 直接读取整谱文件。编辑器草稿、前端快照和整谱 JSON 的用途见[保存方式](capabilities.md#保存方式)。

| 选项 | 默认值 | 作用 |
| --- | --- | --- |
| `width` | `480` | 排版可用宽度，单位 pt。乐谱指定的印刷宽度优先。左右共预留 10 pt，实际采用的栏宽须大于 10 pt（约 3.528 mm）。未指定印刷宽度时短谱会裁边。连续排版时，指定印刷宽度的五线谱会铺满可用空间。过宽的内容会撑开谱面 |
| `mode` | 乐谱的谱式 | 单次覆盖为 `staff`、`jianpu`、`mixed` 或 `single`，保留原数据。独立符号由内容识别 |
| `embedFonts` | `true` | 按需嵌入 Bravura、Bravura Text、Tinos 和许可。关闭后由显示页面提供相应字体 |

返回 `Promise<string>`，输出为一张连续 SVG，保留试题留白，不含选区、光标和缺拍提示。需要在网页中响应式显示或按页打印时可用 [NotaView](vue.md)。谱码语法错误抛出 `SourceError`，带从 1 开始的 `line`、`column` 和从 0 开始的 UTF-16 `offset`。其余错误以 `Error` 报告。

### 跨环境排版

Node、Rust 和 CLI 共用随包字体的字形度量、字偶距和连字信息。浏览器按显示环境量字。随包 Tinos 只覆盖拉丁子集，中文歌词、圈号等缺字在无浏览器环境中按全角预留空间，显示时仍由设备字体绘制。不同环境下文字边界、谱图高度和临界换行可能有差异。需要固定试卷版面时，建议在同一环境生成最终 SVG，并按实际印刷宽度核对。

## 演奏时间轴

时间轴按实际演奏顺序展开反复记号，无需排版。下面两小节各演奏两次，速度为每分钟 120 拍，总时长 4 秒。

```ts
import { buildPlaybackTimeline, parseScript } from '@notakit/core'

const source = '[nota time=2/4] |: !tempo(120) C4 D4 | E4/2 :|'
const timeline = await buildPlaybackTimeline(source)
const score = await parseScript(source)
const fromScore = await buildPlaybackTimeline(score)
console.log(timeline.duration, fromScore.bars.map(b => b.bar)) // 4, [1, 2, 1, 2]
```

浏览器及 Node 入口提供 `buildPlaybackTimeline(input: string | NotaScore): Promise<PlaybackTimeline>`，Rust 入口为 `nota_core::performance::build(&score)`。谱码解析失败时抛出 `SourceError`。计时问题和未模拟的演奏效果见 `warnings`。

| 字段 | 单位和约定 |
| --- | --- |
| duration、beats | 总秒数与四分音符总数，包含休止与可确定时长的留白 |
| voices | 按乐谱次序的声部 ID、分部 ID 和名称 |
| bars | 演奏顺序中的每次访问。bar 为从 1 开始的书写序号，occurrence 为该小节第几次出现，measure 为模型 ID。另有 start、end、beat、meter、fifths 和 minor |
| notes | 按起音排序。start/end 是原速秒数，beat/endBeat 是四分音符数。voice、event 为目标声部和事件，note 是来源单音 ID，打击乐为 null。pitch 和 velocity 为 MIDI 音高与力度 |
| tempos、clicks | 分段速度对应的 beat、time、bpm，以及节拍器的 time 和强拍标志 down |
| anchors | 同刻事件 ID 合并为 events，保留休止和延音后段的定位点。每个 PlaybackPosition 带 bar、measure、occurrence、time 和 beat |

演奏数据由乐谱推导，不能写回替代 NotaScore。原位重复用目标重复记号定位。使用 [Audio](audio.md) 播放或将同一结果交给 [MIDI 导出](formats.md#midi-导出)。

## Rust 与命令行

### Rust

在仓库内通过路径依赖使用 `nota-core`（目录 `nota-core/render`）。只渲染结构化乐谱时不需要依赖 `nota-script`。

```rust
use nota_core::{render_svg, NotaScore, RenderOptions, View};

fn preview(score: &NotaScore) -> Result<String, String> {
    render_svg(score, RenderOptions {
        width: 360.0,
        mode: Some(View::Mixed),
        ..Default::default()
    })
}
```

若输入是谱码，先调用 `nota_script::parse(source)`。若输入为整谱 JSON，可用 `serde_json::from_str::<NotaScore>(json)`。渲染时统一校验结构和精确拍位。

### 命令行

从仓库根目录构建本机二进制，只需 Rust 工具链。将 SVG 写入标准输出，错误写入标准错误并返回非零退出码。

```sh
cargo build --manifest-path nota-core/Cargo.toml --locked --release -p nota-svg
nota-core/target/release/nota-svg --json score.json > score.svg
nota-core/target/release/nota-svg --mode mixed --width 360 melody.nota > melody.svg
printf 'C4 D4 E4 F4' | nota-core/target/release/nota-svg > example.svg
```

省略文件名或使用 `-` 时读取标准输入。可用 `--no-embed-fonts` 关闭字体嵌入。
