# 第三方来源与许可

NotaKit 采用 [Apache-2.0](LICENSE) 许可。项目使用的第三方代码、字体、音色和示例乐谱各自适用下列许可。

## 第三方开源代码

### Dolce

NotaKit 的乐谱排版与绘制模块基于 [Dolce](https://github.com/lodebar2026/dolce) 的部分代码开发，并在此基础上重新设计了排版流程，扩展了多声部编辑、精确计时、简五对照及打印排版等能力。

感谢该项目在简谱、五线谱排版及音乐符号绘制方面的开源贡献。

基于 Dolce 0.9.1（[440b96a](https://github.com/lodebar2026/dolce/tree/440b96a0542c9819af878aa52d187f4aa4a96499)）。

Copyright (c) 2026 lodebar2026 · [MIT License](licenses/Dolce.txt)

### 界面与格式转换

- Vue 3 与 Vue 运行时采用 MIT 许可。Lucide 的许可文件包含 ISC 和源自 Feather 的 MIT 声明。
- 工具提示按需加载 `interestfor` 和 `@oddbird/popover-polyfill`，两者采用 BSD-3-Clause 许可。
- MusicXML 和 MXL 读写使用 [saxes](https://github.com/lddubeau/saxes/blob/v6.0.0/LICENSE)（ISC）、其依赖 `xmlchars`（MIT）和 `fflate`（MIT）。

## 字体

- [Tinos](https://github.com/googlefonts/tinos) 使用 Google Fonts 提供的拉丁字符子集，采用 [SIL OFL 1.1](licenses/Tinos.txt) 许可。
- [Bravura 和 Bravura Text](https://github.com/steinbergmedia/bravura) 由 Steinberg Media Technologies GmbH 开发，用于绘制音乐记号与和弦符号，采用 [SIL OFL 1.1](licenses/Bravura.txt) 许可。

## MP3 编码

Studio 导出 MP3 时按需加载 [@breezystack/lamejs 1.2.7](https://github.com/shijinyu/lamejs)，使用 [LAME](https://lame.sourceforge.io/) 编码器。该模块采用 LGPL-3.0 许可，随网站单独分发。[上游声明](licenses/lamejs.txt) · [LGPL](https://www.gnu.org/licenses/lgpl-3.0.html) · [GPL](https://www.gnu.org/licenses/gpl-3.0.html)

## 可选音源引擎

Studio 按需加载 [@notakit/polyphone](polyphone/README.md)。Polyphone 的合成核心与 Web 播放器由 Davy Triponney 等开发，适配器和引擎按 [GPL-3.0-or-later](licenses/polyphone/Polyphone.txt) 提供。随附 [libsndfile](licenses/polyphone/libsndfile.txt)、[libogg](licenses/polyphone/ogg.txt)、[libvorbis](licenses/polyphone/vorbis.txt) 和 [Emscripten](licenses/polyphone/Emscripten.txt) 声明。引擎源码和构建脚本随站点放在 licenses/polyphone/source。组合应用的分发需单独核对许可及源码提供方式。

## 音色资源

节奏和节拍器采用 MuseScore Studio 4.7.4 随附的 MS Basic.sf3（MuseScore_General）中的 Clap、High Woodblock 和 Low Woodblock。三枚采样解码为 44.1 kHz 单声道 PCM16，采用 [MIT 许可，含完整署名与致谢](licenses/MS-Basic.txt)。

FluidR3 GM 的原声三角钢琴音色（Acoustic Grand Piano）由 Frank Wen 制作，经 Benjamin Gleitzman 的 [midi-js-soundfonts](https://github.com/gleitz/midi-js-soundfonts) 项目预渲染，采用 [CC BY 3.0 US](https://creativecommons.org/licenses/by/3.0/us/) 许可。

[原始署名与许可说明](licenses/FluidR3.txt)

## 示例乐谱

### 莫扎特《小星星变奏曲》K. 265

[谱例](src/examples/mozart-k265.nota)以 [Noctave 版 MusicXML](https://noctavepiano.com/en/sheet-music/mozart-variations-k265/) 为底本，参照[《新莫扎特全集》](https://dme.mozarteum.at/DME/nma/nma_cont.php?vsep=199&gen=1&l=1&p1=49)校订并重新排版，沿用 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 许可。

原署名为 Noctave, d’après la saisie MuseScore de 시읽어주는 남자 (CC0) / jeu de données PDMX。

### 德沃夏克《柏树》第五首 B. 152

[谱例](studio/src/examples/cypresses-5.notascore)取自 [OpenScore String Quartets](https://github.com/OpenScore/StringQuartets/blob/2614b0b2958dd1ce3f52e172a43e5f4d0e29570f/scores/Dvo%C5%99%C3%A1k%2C_Anton%C3%ADn/Echo_of_Songs%2C_B.152/sq24883141.mxl)，由 flutemouse 转录，采用 [CC0 1.0](https://github.com/OpenScore/StringQuartets/blob/2614b0b2958dd1ce3f52e172a43e5f4d0e29570f/LICENSE.txt)。NotaKit 将标题和分部名称译为中文，并补回一处渐弱记号。

## 其他依赖及许可

部署时请保留 `dist/LICENSE`、`dist/THIRD_PARTY.md` 和 `dist/licenses/` 目录。目录中包含第三方许可文件和 Rust 依赖清单（`rust/packages.txt`）。
