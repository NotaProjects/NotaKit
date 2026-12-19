//! NotaCore 的共享绘图模块，源自 Dolce 的排版与绘制代码。
//! 简谱和五线谱通过 [Env] 共用字形度量和绘图环境。
//! [text] 负责量字与缓存，[style] 推导谱面样式，[scene] 生成场景节点、命中数据和 SVG。

#![cfg_attr(docsrs, feature(doc_cfg))]

pub use crate::scene::build::Env;

// 并入的排版底座（原各自一个 crate）：量字、页面场景、样式
pub mod scene;
pub mod incremental;
pub mod style;
pub mod text;

mod drawing;
mod jianpu;
mod labels;
mod marks;
mod spans;

// 绘图模块按用途分目录，调用方仍从 crate 根路径访问。
pub use drawing::{barline, dot, prims, spacing, upperband};
pub use jianpu::{
    accidental, augdot, beatgroup, dash, grace, jpglyph, jpnumber,
    jpslide, jptremolo, keysig, stack, timesig,
};
pub use labels::{chord, header, sectionword, syllable};
pub use marks::{arpeggio, articulation, breath, dynamics};
pub use spans::{arc, ending, hairpin, tuplet};

/// SMuFL 字形名 → 一个字的串（`GlyphCodes.xxx`）。名字写错是编程错误，直接 panic。
pub fn glyph(name: &str) -> String {
    crate::scene::smufl::glyph_code(name).unwrap_or_else(|| panic!("没有这个 SMuFL 字形名：{name}")).to_string()
}

/// 码位 → 一个字的串（`String.fromCharCode`，PUA 码位不在源码里写字面字符）。
pub(crate) fn cp(n: u32) -> String {
    char::from_u32(n).map(String::from).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn glyph_names() {
        for n in [
            "csymAccidentalSharp", "csymAccidentalFlat", "csymAccidentalNatural", "accidentalDoubleSharp", "accidentalDoubleFlat",
            "accidentalSharp", "accidentalFlat", "accidentalNatural", "tuplet0", "fermataAbove", "articAccentAbove",
            "articMarcatoAbove", "articTenutoAbove", "articStaccatissimoAbove", "articStaccatoAbove", "dynamicPiano",
            "dynamicMezzo", "dynamicForte", "dynamicRinforzando", "dynamicSforzando", "dynamicZ", "dynamicNiente",
            "csymHalfDiminished", "csymAugmented", "csymDiminished", "wiggleTrillSlow",
        ] {
            super::glyph(n);
        }
    }
}
