# @notakit/formats

独立的 TypeScript 转换包，浏览器和 Node.js 通用。无需 Vue、Rust 或 WASM。运行 `pnpm pack:formats` 后，在接入方用 `pnpm add ./实际文件名.tgz` 安装。开发时运行 `pnpm test:formats`。

调号、各音名的升降、简谱起点、拍号分子上限和附点时值表由仓库内的 Rust `nota-score` 生成。修改引擎对应规则后，在仓库根目录执行 `pnpm generate:theory`，检查并提交 `formats/core/tables.ts`，再运行 `pnpm test` 和 `pnpm test:formats`。转换包在运行时直接读取这些表。外部格式的单位、舍入、可表达范围和损失提示由各编解码器处理。需要完整的 NotaScore 语义校验时，可在转换成功后另用 [Core](core.md) 的 `validateScore`。

```ts
import { importABC } from '@notakit/formats/abc'

const result = importABC('X:1\nM:4/4\nL:1/4\nK:G\nG A B c | d4 |]')
console.log(result.warnings)
if (result.ok) {
  const { exportMusicXML } = await import('@notakit/formats/musicxml')
  const xml = exportMusicXML(result.data)
  console.log(xml.warnings)
  if (xml.ok) console.log(xml.data)
  else console.error(xml.errors)
} else {
  console.error(result.errors)
}
```

## 接口

| 子路径 | 导入 | 导出 | 文件 |
| --- | --- | --- | --- |
| /abc | importABC | exportABC | .abc |
| /fanqie | importFanqie | exportFanqie | 番茄简谱 .txt |
| /fanqie | importFanqie | exportFanqieProject | 番茄简谱项目 .json |
| /jpwabc | importJPWABC | exportJPWABC | JP-Word .jpwabc |
| /musicxml | importMusicXML | exportMusicXML | .musicxml、.xml |
| /mxl | importMXL | exportMXL | 压缩 MusicXML .mxl |
| /midi | — | exportMIDI | MIDI .mid |
| /notascore | importNotaScore | exportNotaScore | NotaScore .notascore |

文本格式接收字符串或 Uint8Array，导出文本。JP-Word 建议用同一子路径的 `encodeJPWABC(result.data)` 生成带 BOM 的 UTF-16LE 字节。MXL 读写均用 Uint8Array。导出接收编辑器的 `getScore()`，导入成功后可将 `data` 传给 `replaceScore()` 或 `renderSvg()`。

每份导入文件最大 16 MiB。字符串按 UTF-8 计算，字节数组按文件实际大小计算。每份乐谱最多导入 200,000 个事件和 200,000 个单音。倚音计入事件，和弦内各音分别计入单音。ABC 单个音符或休止符的时值最多为 128 个全音符，拆分后仍计入全谱上限。

所有转换函数同步返回 `{ ok, data, warnings, errors }`。警告表示有信息损失或使用了默认值，相同说明只报告首处。错误会终止转换，返回首个错误、此前的警告和 `data: null`。诊断包含 format、severity、code、message，可定位时带 line、measure（从 1 开始）、part 或 voice。错误码包括 invalid-input、invalid-xml、invalid-archive 和 unsupported。警告码为 conversion-loss。建议展示警告，确认后再替换或下载，并保留原文件。

## Playground 和 Studio 的读写方式

转换包直接在外部格式和 NotaScore 之间转换。是否写成 NotaScript 由接入方决定。

- **Playground** 演示 NotaScript 与可视化编辑的双向同步。打开 MusicXML / MXL、ABC、番茄简谱或 JPWABC 时，先在独立会话中把转换得到的 NotaScore 写成谱码，成功后才会替换当前乐谱。编辑器的 `v-model:source` 始终读写字符串。导出时从当前谱码生成目标文件，原文件保持不变。若需要按原格式写回，请直接在 [Nota Studio](https://nota.tonyliu.net/) 中打开原文件。
- **Studio** 新谱默认保存为 `.notascore`。工作台直接编辑 NotaScore，记住来源格式，保存时交给对应写出器。打开 MusicXML 后可以按 MusicXML 保存，打开 MXL 后仍保存为压缩文件。能否写成 NotaScript 只影响谱码操作。原格式保存仍需检查转换损失。

## NotaScore 文件

`.notascore` 是 UTF-8 JSON。v1 在顶层乐谱字段之外包含 `"format": "NotaScore"` 和 `"version": 1`。文件版本与包版本、Git 提交号独立。修改内存结构时，在这个读写入口处理文件格式差异。读取未知版本会返回 `unsupported`，不会尝试按当前结构解释。

`importNotaScore(input)` 返回的 `data` 是可传给其他写出器的模型。`exportNotaScore(score)` 接受模型对象或 `editor.getScoreJSON()` 的原文。编辑器可将 `importNotaScore(input, { raw: true })` 成功返回的 JSON 原文传给 `editor.replaceScore()`，避免大整数经过 JavaScript 重写。文件层检查版本和基本结构，引用、拍位等音乐语义交给 Core 校验。

## 字体与页面

字体保存在 `print.fonts`，每类文字独立保存字族、pt 字号、粗体和斜体。纸张、方向、四边页边距分别保存在 `print.paper`、`print.landscape`、`print.margins`，页边距依次为上、右、下、左。参见[谱码示例](music-syntax.md#字体与页面)。

| 格式 | 字体 | 页面 |
| --- | --- | --- |
| MusicXML / MXL | 读写文字、歌词默认字体及匹配到的谱头文字。局部样式逐属性比较，共同属性提升到整谱，有差异的属性保留默认值并提示 | 按 [scaling](https://www.w3.org/2021/06/musicxml40/musicxml-reference/elements/scaling/) 换算线距和 [page-layout](https://www.w3.org/2021/06/musicxml40/musicxml-reference/elements/page-layout/)。奇偶页不同或曲中改变设置时提示 |
| ABC | 标题、副标题、署名、歌词、表情及速度的字体指令 | 支持 [ABC 排版指令](https://englishtap.com/music/abcplus_en.pdf#page=183)中的纸张宽高、横向、四边边距和谱行宽度。只写部分页面尺寸时，缺少的边按 A4 补齐并提示 |
| JPWABC | [Fonts 节](https://happyeo.gitbooks.io/jp-word-manual/content/06/06.html)按毫米换算字号，保留标题、副标题、署名、调拍号、歌词和表情文字 | `.Options` 的 `Paper` 按宽、高、上、右、下、左读写。边距沿用 [Dolce 排版引擎的顺序](https://github.com/lodebar2026/dolce/blob/440b96a0542c9819af878aa52d187f4aa4a96499/src/style/paper.ts#L32-L38)，尚未用 JP-Word 原软件确认，边距不等时提示核对 |
| 番茄简谱 | 项目 JSON 的 `page_config` 保存标题、副标题、歌词字体和字号。标题与副标题共用字族。专用数字图形无法转成文字字体 | 按[项目绘图网格](https://github.com/Linho1219/open-fanqie/blob/68e2296864aee833f76f8461fee24b9a0edeec3c/packages/core/src/config.ts)换算 A4、A5 的横竖方向、边距和字号。纯脚本缺少页面和字体字段，导出时会提示 |

## 首版范围

面向短谱，支持常见调拍、音高、附点、休止、等长三连音、普通反复、歌词和曲首速度。ABC、JP-Word 与 MusicXML 保留速度拍单位，番茄简谱导出时折算为四分音符并提示。文件中的字体、位置、注释和扩展记号不能保证还原。转换诊断不代替完整格式校验。

- ABC 单曲支持常用字段、声部、和弦、临时记号、八度、前倚音、延音及圆滑线、力度、和弦标记、歌词跳小节与延长、常用反复房号、明确换行和双段 ABA 回跳。和弦内部各音可写等长时值，整体时值再乘上和弦外的倍率。暂不支持异时值和弦、完整方言、多曲集和任意连音比例。
- 番茄简谱使用 B、Z、D、P、J、Q、C 字段，支持编号曲行和词行、单次序号房号、前后倚音、力度、渐强渐弱、换气、保持音、延长号、曲行换行、分页和小节起点的临时声部。同一谱表内没有独立歌词的第二声部写回 `{dsb …}`。无法内嵌的附加声部会提示并拆为独立谱表。无法写出和弦内音。
- JP-Word 支持单声部、`{Voices}` 命名声部分组和 `.Voice.RH`、`.Voice.LH` 钢琴双谱表。歌词和文字附件按源文件中的小节顺序定位，支持分段、多段词和连续占位。识别 `g`、`d` 高低八度、和弦、前倚音、常用奏法、速度拍单位、曲中转调变速和显式换行分页。文字附件保留音符锚点，自定义坐标和部分谱头布局会提示变化。暂不还原 `.Repeat` 演唱顺序，导出多谱表时需要每个谱表各有一个连续声部。
- MusicXML 使用 score-partwise，支持多分部、分部名、自定义小节号、双谱表、多声部、三连音括号、歌词词内位置、变动 divisions、backup、forward、隐藏休止、单音倚音、反复房号、连杠、歌词延长、常用奏法、指法和谱表分组。文字保留上下方位置，带 `offset` 的文字按当前时间和 divisions 换算为小节内固定拍位，支持负偏移落在本小节内。支持曲中随音换谱号，以及有明确起止标记的两层等分三连音（内层累计比例 9:4）。暂不支持移调乐器、倚音和弦及异时值和弦。MXL 按 META-INF/container.xml 的首个 rootfile 读取，压缩文件和单个展开条目限 16 MiB。
- 独立符号、考试留空等目标格式无法表达的对象会阻止导出。Playground 打开文件时若无法写成谱码，会保留当前作品并报告原因。

番茄的 `9`、JP-Word 的 `x` 和 MusicXML 的 `unpitched` 可作为圆滑线端点，支持与有音高音符混用。《太阳出来喜洋洋》中的 6 条节奏符头弧线已保留。导出乐句线时，这些格式使用圆滑线保留范围并提示类型变化。ABC 暂不支持节奏符头。

文字可跟随音符或使用 `!at(1/4){!text("慢",below)}` 固定在小节内。自定义偏移按时值计算，不支持任意横纵坐标。按音乐语义验收，自动换行、间距和曲线形状可以重新排版。

格式行为参考 [Dolce 的格式模块](https://github.com/lodebar2026/dolce/tree/440b96a0542c9819af878aa52d187f4aa4a96499/crates/model/src/formats)、[ABC 2.1](https://abcnotation.com/wiki/abc%3Astandard%3Av2.1/) 和 [MusicXML 4.0](https://www.w3.org/2021/06/musicxml40/)。

## 真实曲谱回归记录

2026-12-17 在本地验证了以下公开样本。仓库只保留自行编写的精简回归用例。Dolce 的[批量语料单独存放](https://github.com/lodebar2026/dolce/blob/440b96a0542c9819af878aa52d187f4aa4a96499/.gitignore#L17-L19)。

| 格式 | 原始样本 | 选取方法 |
| --- | ---: | --- |
| JPWABC | 1 | [Dolce 内置示例](https://github.com/lodebar2026/dolce/blob/440b96a0542c9819af878aa52d187f4aa4a96499/src/editor/sample.ts)《圣哉，圣哉，圣哉》，16 小节、4 段歌词 |
| JPWABC | 5 | [BrainYou 公开曲例](https://github.com/brianyaucy/brainyou_music_simple_score/blob/788fc71d0cf1186fbc98349729e88fc0a2709fd4/src/demos/builtInScores.ts#L51-L177)中的《茉莉花》《小星星》《欢乐颂》四部合唱、《致爱丽丝》节选和《送别》 |
| JPWABC | 2 | [music-teach 的《さくら》](https://github.com/sdy623/music-teach/blob/e30ef5286b850d20ffce862db51764f49eb5bcbc/public/fixtures/sakura.jpwabc)和 [genshin-jianpu-editor 的《Avid》钢琴节选](https://github.com/StarryCosmosPiano/genshin-jianpu-editor/blob/c568c014186e1eada27b4ee9e40723071b545511/src/bootstrap/sample.ts#L8-L24) |
| 番茄简谱 | 5 | [open-fanqie 示例目录](https://github.com/Linho1219/open-fanqie/tree/68e2296864aee833f76f8461fee24b9a0edeec3c/packages/legacy-app/public/Public/examples) 编号 37、43、61、63、110760 的项目 JSON 及 code 字段 |
| ABC | 513 | music21 的 [book1.abc](https://github.com/cuthbertLab/music21/blob/564085f367b599afea761a41ebe2e3766aeab8c5/music21/corpus/airdsAirs/book1.abc) 与 [altdeu10.abc](https://github.com/cuthbertLab/music21/blob/564085f367b599afea761a41ebe2e3766aeab8c5/music21/corpus/essenFolksong/altdeu10.abc)，按行首 X: 分曲后分别取全部 200 首和 313 首 |
| MusicXML / MXL | 6 | [music21 巴赫曲集](https://github.com/cuthbertLab/music21/tree/564085f367b599afea761a41ebe2e3766aeab8c5/music21/corpus/bach) 中 BWV 67.4、69.6 的 XML 和 1.6、10.7、101.7、102.7 的 MXL |

532 份原始样本均通过导入、谱码写出、SVG 渲染及同格式导出回读。另对照了首次导入、谱码回读及同格式回读后的字体、纸张、方向、线距和页边距，番茄使用项目 JSON。另用两本 ABC 各自的前 20 首生成 40 份 JPWABC 做转换回归，未计入原始样本。逐小节比较了普通音符的音高与时值、休止及隐藏状态、三连音、前后倚音、歌词段号和对位。《同一首歌》中的临时声部和主声部仍共用谱表，谱表分组往返均为 3 个谱表。Chrome 另测全部 19 份非 ABC 原始样本、11 首 ABC 和一个固定拍位文字样例。

新增的 7 份 JPWABC 曲例中，1 份是独立文件，6 份取自项目内嵌的谱文，含短曲和节选。首次导入独立核对了 337 个音符或和弦的时值、353 个音的音高、207 个歌词音节的文字顺序和 10 条圆滑线的端点。《欢乐颂》的第二段词从源文件第 17 个小节开始，对应女高音第 5 小节。《小星星》中英文各 42 个音节逐音对位。《さくら》的 42 个音对应 38 个歌词音节和 6 个空位，压缩最后 2 个空位并提示，保留全部实字。文字附件仍在第 3 小节第 2 个音。另测同项目的语法示例，不计入曲例数量。

首次导入另与原始数据对照。番茄简谱的 1,035 个歌词汉字及《圣哉，圣哉，圣哉》的 180 个歌词汉字按出现顺序逐字核对。另核对《太阳出来喜洋洋》第二个“太”落在第 6 小节第一个音、《时间都去哪了》保留尾字“了。”，以及番茄示例中 52 个力度、延长、保持和换气标记的分类计数。ABC 的 book1 中 194 行 Q 字段和 3 行省略 Q 前缀的速度值与拍单位均已对照原文。另核对超长音、跨小节变音延续、倚音起弧、等长和弦、风笛调号和 ABA 回跳样例。6 份 MusicXML/MXL 使用独立 XML 解析器核对了 141 个歌词文本的内容与顺序，以及 83 个延长号、108 个显式变音记号、242 组一级连杠和 18 条延音线的数量。再导出的 6 份 MusicXML 均通过 4.0 XSD 校验。仓库中的首次导入用例另行检查歌词和记号所在的音符、弧线端点、速度拍单位及房号。

上述计数不覆盖所有落音位置或原软件的版式。番茄示例中有多出的右括号、不同声部的弧线端点、休止上的手动连杠和过多的歌词占位。转换器保留可定位的歌词实字，对压缩空位或缺失的端点给出诊断。ABC 的超长音会拆分，跨音延续用延音线表示。小节内部的房号通过隐藏小节线分隔。风笛调号 `Hp` 和部分调式使用相同升降号的大小调表示。非标准 I 指令和反引号间距仍可能提示未保留。MusicXML 的八度谱号改用普通谱号并保留实际音高，同调号的不同分部调式沿用首个分部的调式，歌词保留音节文字但没有独立的单词分段字段。

## MIDI 导出

```ts
import { buildPlaybackTimeline } from '@notakit/core'
import { exportMIDI } from '@notakit/formats/midi'

const timeline = await buildPlaybackTimeline('!tempo(90) C4 D4 E4 F4')
const bytes = exportMIDI(timeline) // Uint8Array
```

已有编辑器时传入 `editor.getPlaybackTimeline()` 即可。根入口也导出 exportMIDI。写出标准 MIDI Type 1，四分音符 960 ticks，指挥轨保存速度、调号和拍号，其余每声部一轨。第 10 通道用于打击乐。单端口最多 15 个有音高声部，超出可编码范围时抛错。导出沿用时间轴的反复、跳转、延音和奏法，保留结尾休止。结果不含节拍器、试听音、临时混音、变速、排版或歌词。当前仅支持 MIDI 写出。
