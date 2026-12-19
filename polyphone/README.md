# @notakit/polyphone

可选的 Polyphone 音源适配器，使用浏览器模块 Worker 和 WebAssembly。按需导入，默认播放无需加载本包。配合支持模块 Worker 打包的构建器使用。Vite 开发环境请将 `@notakit/polyphone` 加入 `optimizeDeps.exclude`，让 Worker 路径以本包为基准。

```ts
const { polyphone } = await import('@notakit/polyphone')
const bank = await polyphone.open(file.name, [{ path: file.name, data: file }])
const preset = bank.presets.find(p => p.bank === 0 && p.program === 40)
if (preset) player.setInstrument(voiceId, bank.instrument(preset))
// 停止播放和导出、解除全部引用后执行 bank.dispose()
```

SF2、SF3、DLS 支持单文件。SFZ 传入入口的相对路径和同目录树内的文件列表，保留大小写和子目录。已测试外部 PCM WAV。所用 libsndfile 关闭外部编解码器和 MPEG，复杂 SFZ 指令、压缩外部采样及厂商扩展可能无法使用。导入的音色与导出录音的许可由使用者核对。

每次 open 创建一个 Worker。相同音源的声部应共享 SoundBank。文件按 64 KiB 分块读取，JS 文件缓存合计最多 4 MiB。合成器初始复音数为 128。按预设和琴键加载采样，在 Worker 中按音高与力度合成单音，Web Audio 负责排程、混音及导出。每个持续音最多预合成 3 秒，超长音交叉淡化循环最后一秒，音尾由播放器淡出。多音连奏、踏板、释放触发和随机轮换不等同于连续 MIDI 合成。首次播放需等待音符准备，音符种类多时会占用更多内存。

## 许可和重新构建

本适配器按 GPL-3.0-or-later 提供。Polyphone synth_core 和 web_player 来自 Davy Triponney 等的 [Polyphone](https://github.com/davy7125/polyphone/tree/2a5c6adcfd775dc8844c4a655ae5ef69b29426bf)，构建时将 voicelist.cpp 中初始复音配置改为 128。新增入口、预设枚举、单键解码和独立触发见 native/bridge.cpp。使用 libsndfile 1.2.2、libogg 1.3.5、libvorbis 1.3.7。许可文本在包内 licenses 或仓库 licenses/polyphone。

native/upstream.tar.gz 包含以上引擎及库的对应源码和 Emscripten 两个 port 的源压缩包。安装 Emscripten 7.0.1、CMake 4.5.1 后，在本目录运行以下命令。默认使用 Emscripten 的 ogg、vorbis 端口，可用随附的 zip 初始化 EM_PORTS。

```sh
mkdir -p deps
tar -xzf native/upstream.tar.gz -C deps
DEPS="$PWD/deps" sh native/build.sh
```

产物 engine.mjs 内嵌 WASM。发布组合应用前须另行核对应用许可和对应源代码的交付范围。
