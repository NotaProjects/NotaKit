# NotaKit

NotaKit 是一套可自由组合的 Vue 3 乐谱编辑与展示组件。你可以在应用里嵌入完整的编辑器，也可以只展示一段旋律。需要读写谱码、检查节拍、生成谱图或计算演奏时间时，可以单独使用它的乐谱引擎 [NotaCore](#notacore-乐谱引擎)。

[首页](https://visotc.github.io/NotaKit/) · [在线体验](https://visotc.github.io/NotaKit/playground/) · [Nota Studio](https://nota.tonyliu.net/) · [Apache-2.0](LICENSE) · [第三方来源与许可](THIRD_PARTY.md)

## 从哪里开始

- **试写一段旋律**　打开 [Playground](https://visotc.github.io/NotaKit/playground/)，跟着示例录入音符、试听或打印（操作细节见[使用指南](docs/playground.md)）。Playground 不会自动保存乐谱。要保留作品，请在「分享与导出」中下载乐谱文件。可以用 [Nota Studio](https://nota.tonyliu.net/) 打开 `.nota` 文件继续创作。
- **在 Vue 中编辑或展示**　[Vue 接入指南](docs/vue.md) 介绍了默认编辑器 `<NotaEditor />` 和只读谱面 `<NotaView source="C4 D4" />`。需要[自定义布局](docs/vue.md#自定义编辑布局)时，可以让工具栏、谱面和软键盘共用一个 `useNotaEditor()` 实例，也可以[自己写控件](docs/vue.md#headless-editor)。
- **在 Node.js 或浏览器里直接改谱**　[无框架编辑会话](docs/editor.md) 支持选音、输入、剪贴板、撤销和草稿恢复，可用本地的 `@notakit/editor` 包独立接入。
- **给乐谱配上声音**　组件默认静音。接入[可选播放器](docs/audio.md)后，可以从选中音起播、循环练习或在录入时试听。自定义播放器和 [MIDI 导出](docs/formats.md#midi-导出)可以共用同一份[演奏时间轴](docs/core.md#演奏时间轴)。
- **和其他制谱软件交换文件**　[格式转换指南](docs/formats.md) 列出了 MusicXML、MXL、ABC、番茄简谱和 JP-Word 的读写范围，以及转换时可能丢失的信息。

## NotaCore 乐谱引擎

NotaCore 是 NotaKit 的乐谱引擎，用 Rust 编写，通过 WebAssembly 在浏览器和 Node.js 中运行。它把 [NotaScript 谱码](docs/music-syntax.md) 解析为结构化的 [NotaScore](docs/score-model.md)，按各声部的实际拍位对齐音符，再安排谱行和分页。编辑器的撤销、草稿恢复和播放时的反复跳转也由这套引擎处理。

可以直接在 Nota Studio 里打开两份完整乐谱，看看同一套引擎怎样处理不同编制。

- [德沃夏克《柏树》第五首](https://nota.tonyliu.net/#cypresses-5)　从第一小节看四件弦乐器怎样交错进入，按空格播放，跟着光标读总谱。
- [莫扎特《小星星变奏曲》K.265](https://nota.tonyliu.net/#mozart-k265)　从主题翻到十二段变奏，观察钢琴左右手的音符如何对齐，以及密集的谱面怎样换行和分页。

### 独立使用引擎

[安装 `@notakit/core`](docs/core.md#安装与初始化) 后，在浏览器和 Node.js 中都可以独立处理乐谱，无需挂载 Vue 组件。例如，解析一次谱码，就可以用同一份乐谱检查节拍、生成简谱和计算演奏时长。

```js
import { parseScript, validateScore, renderSvg, buildPlaybackTimeline } from '@notakit/core'

const score = await parseScript('[nota time=2/4] C4 D4 | E4/2')
const report = await validateScore(score)
if (report.valid) console.log(report.issues)

const svg = await renderSvg(score, { mode: 'jianpu' })
const timeline = await buildPlaybackTimeline(score)
console.log(timeline.duration)
```

[引擎指南](docs/core.md) 分别介绍[谱码读写与校验](docs/core.md#独立读写与校验)、[SVG 渲染](docs/core.md#排版与-svg-渲染)、[演奏时间轴](docs/core.md#演奏时间轴)和 [Rust 与命令行接入](docs/core.md#rust-与命令行)。另可查阅[排版原理](docs/layout.md)、[当前能力与限制](docs/capabilities.md)和供 AI 使用的 [NotaScript 速查表](docs/ai-notascript.md)。

## 运行

已有依赖和 `.generated/` 时，运行 `pnpm dev --host 127.0.0.1`，打开终端给出的地址进入首页。在同一地址下打开 `/playground/` 体验组件，或打开 `/studio/` 查看[内置工作台示例](studio/README.md)。

首次构建需要 Node.js、pnpm 和 Rust。当前在 macOS arm64 用 Node 26.15.0、pnpm 12.29.0、Rust 1.100.1 和 wasm-bindgen-cli 0.2.120 验证。若已有 rustup，可用以下命令准备工具并启动。

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.120 --locked
pnpm install --frozen-lockfile
pnpm engine
pnpm dev --host 127.0.0.1
```

Rust 源码、字形资源或锁文件变化后重新执行 `pnpm engine`。

引擎的排版、字形和绘制源码均在 `nota-core/`。构建按 Cargo.lock 解析 Rust 依赖，生成物写入 `.generated/`。依赖已缓存时可用 `CARGO_NET_OFFLINE=true pnpm engine` 离线构建。

简谱、调号和软键盘使用随包加载的 Tinos 粗体。引擎等到字体就绪再量字。独立 SVG 按需内嵌 Tinos、Bravura、Bravura Text 和对应许可，加载完成后可离线导出。Tinos 使用拉丁字符子集，中文歌词和其他未覆盖的字符仍由设备字体显示。

| 命令 | 用途 |
| --- | --- |
| `cargo test --manifest-path nota-core/Cargo.toml --workspace --locked` | 验证模型、计时、读写、编辑与排版 |
| `pnpm pack:core` | 生成包含浏览器和 Node.js 入口的 `.generated/notakit-core-<版本>.tgz` |
| `pnpm test:core` | 构建并测试独立包的无浏览器渲染 |
| `pnpm pack:editor`、`pnpm test:editor` | 构建本地无框架编辑包、验证 Node.js 会话。该包暂不随版本标签发布 |
| `pnpm pack:vue` | 在 Git 仓库中打包，生成 `.generated/notakit-vue-<版本>.tgz` |
| `pnpm pack:audio` | 生成包含本地钢琴采样和许可的可选音频包 |
| `pnpm pack:formats` | 打包格式转换和独立 MIDI 导出入口 |
| `pnpm test` | 检查录入、分小节、音高拼写、保存和撤销 |
| `pnpm build` | Vue 类型检查并构建到 `dist/` |
| `pnpm test:formats` | 验证格式转换、文件往返与 MIDI 导出 |
| `pnpm test:vue` | 用 Chrome 验证 Vue 发布包、自定义与官方控件、批量展示、多视图同步和拖动导出 |
| `pnpm test:browser` | 重新构建并使用已安装的 Chrome 验证交互和打印，测试用端口 4173 |
| `pnpm preview` | 预览已构建的静态站点 |

## 自动构建

[Playground 工作流](.github/workflows/pages.yml) 构建引擎和网站，运行 Rust、Vitest、Core、Vue、Formats 和浏览器测试。全部通过后，可在对应的 Actions 运行记录中下载构件。

| 触发方式 | 可下载内容 | 网站部署 |
| --- | --- | --- |
| 推送 Beta 或 RC 标签 | Core、Vue、Audio、Formats 四个安装包和静态网站 | 无 |
| 推送正式版标签 | 同上 | GitHub Pages 和 EdgeOne 中国大陆站 |

工作流仅在推送带 `v` 前缀的版本标签时运行，例如 `v0.1.1`、`v0.1.2-beta.1` 或 `v0.1.2-rc.1`。正式版标签须指向 `main` 历史中的提交。单独推送分支或创建 PR 不触发构建。

首次部署前，在仓库的 Settings → Pages → Source 选择 GitHub Actions，允许 `github-pages` 环境从 `v*` 标签部署，并为 EdgeOne 配置 `EDGEONE_API_TOKEN`。工作流不向 npm 发布包。

标签构建使用触发本次运行的标签。本地构建使用直接指向当前提交的最高版本标签，前缀 `v` 可省略。

未打标签时，使用当前提交历史中版本号最高的正式标签作为基准，Beta 和 RC 不参与递增。首次正式发布前使用 `0.0.0-alpha.g<短哈希>`。从 `v0.1.0` 继续开发时，版本按以下规则递增。

- 默认使用 `0.1.1-alpha.g<短哈希>`。
- 如果之后的提交标题包含 `feat!:`、`fix(core)!:` 等不兼容标记，或正文有以 `BREAKING CHANGE:`、`BREAKING-CHANGE:` 开头的行，使用 `0.2.0-alpha.g<短哈希>`。同一轮开发只递增一次。

本地推算版本需要包含正式标签及后续提交的 Git 历史。

「关于」和下载的压缩文件名显示版本号与提交短哈希，例如 `0.1.0-g123abcd`。解压后的安装包名如 `notakit-vue-0.1.0.tgz`，包内 `package.json` 的 `version` 为 `0.1.0`，`gitHead` 记录完整提交哈希。
