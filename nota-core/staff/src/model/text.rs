//! 歌词 / 和弦记号 / 文本块。

use crate::tick::Fraction;
use nota_projection::base::js;
use nota_scene::chord::HarmonySeg;
use nota_scene::spacing::AccidentalSide;
use nota_scene::text::syllable::syllable_run;
use nota_scene::text::{CompressMode, Font, MeasureCtx};

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lcr {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug)]
pub struct LyricLayout<'d> {
    pub measure: PmId,
    pub verse: u16,
    pub syllable: &'d str,
    pub position: Option<&'d str>,
    pub chord: ChordId,
    pub offset: Fraction,
    /// 字体（读入后由 `part_set_lyric_font` 等定）；造节点时给空族名、0 号
    pub font: Font,
    /// 标点挤压档（`MixedOptions.punctCompress`）：量宽与绘制共用这一个，绝不能各走各的。
    pub compress: CompressMode,
    pub extend: Option<Fraction>,
    pub x: f64,
    pub y: f64,
    /// 字左缘相对 `x` 的偏移（`lyric_update_width` 把居中折了进来）：横向范围一律从左缘 `x + x_offset` 起量。
    /// 从前轮廓、上方歌词叠放、`place_dynamics_below` 都当中心再减半宽，偏左半个字
    pub x_offset: f64,
    pub width: f64,
    pub prev: Option<LyricId>,
    pub next: Option<LyricId>,
    /// 源里没写、排版时补的段号（`autoVerseNumbers`）；画法同源里写的
    pub auto_prefix: String,
}

impl<'d> LyricLayout<'d> {
    pub fn new(measure: PmId, verse: u16, syllable: &'d str, position: Option<&'d str>, chord: ChordId) -> LyricLayout<'d> {
        LyricLayout {
            measure,
            verse,
            syllable,
            position,
            chord,
            offset: Fraction::int(0.0),
            font: Font::new("", 0.0),
            compress: CompressMode::Halfwidth,
            extend: None,
            x: -1.0,
            y: -1.0,
            x_offset: 0.0,
            width: 0.0,
            prev: None,
            next: None,
            auto_prefix: String::new(),
        }
    }

    pub fn num(&self) -> String { self.verse.to_string() }
    pub fn name(&self) -> String { String::new() }
    pub fn above(&self) -> bool { false }
    /// 印在首字前的段落号（`1.圣` 的 `1.`）与去掉它的正文：`(prefix, text)`
    pub fn split(&self) -> (String, String) {
        let text = js::trim(self.syllable);
        if text.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            if let Some(dot) = text.find('.') {
                return (text[..dot + 1].to_owned(), text[dot + 1..].to_owned());
            }
        }
        (String::new(), text.to_owned())
    }
    pub fn text(&self) -> String {
        self.split().1
    }
    /// 首字前印的段号：源里的（`verseLabel`；没拆开的 `1.圣` 也认），没有才用补的
    pub fn prefix(&self) -> String {
        let p = self.split().0;
        if p.is_empty() {
            self.auto_prefix.clone()
        } else {
            p
        }
    }
    /// 词首 / 词尾（`<syllabic>`）
    pub fn begin(&self) -> bool {
        matches!(self.position, None | Some("single" | "begin"))
    }
    pub fn end(&self) -> bool {
        matches!(self.position, None | Some("single" | "end"))
    }
    pub fn empty(&self) -> bool {
        self.text().is_empty()
    }

    /// [前导非CJK宽, CJK段宽, 尾随非CJK宽]（Lyric::widthInfo 移植）。
    /// 注意：前缀（段落号）不计入，由 drawLrc 单独按固定偏移摆放。
    pub fn width_info(&self, mc: &MeasureCtx) -> [f64; 3] {
        let text = self.text();
        if text.is_empty() {
            return [0.0, 0.0, 0.0];
        }
        // 三段切分与挤压后的笔位走公共那一份（syllable），绘制端拿的是同一串坐标
        let r = syllable_run(&text, &self.font, mc, self.compress);
        [r.lead, r.body, r.tail]
    }
}

/// 和弦名保留原始拼写。上标与变音字形由场景层按文本分段。
#[derive(Clone, Debug)]
pub struct HarmonyLayout<'d> {
    pub measure: PmId,
    pub text: &'d str,
    pub offset: Fraction,
    pub x: f64,
    pub y: f64,
    pub upper: Option<HarmId>,
}
impl HarmonyLayout<'_> {
    pub fn blank(&self) -> bool { self.text.is_empty() }
    pub fn staff(&self) -> f64 { 0.0 }
    pub fn as_plain_text(&self, _: Option<AccidentalSide>) -> String { self.text.to_owned() }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextBlockItem {
    pub font: Font,
    pub text: String,
    pub dy: f64,
    pub music: bool,
    pub superscript: f64,
    /// 原程序里这项的字号（换了字体、画的字号跟着换算时记下原值；歌本按字号算行高用它）
    pub nominal_size: Option<f64>,
    /// 这项之前额外空出的宽（速度标记「♩ = 120」里「=」两侧的空）
    pub pad_before: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBlock {
    pub data: Vec<TextBlockItem>,
    pub x: f64,
    pub y: f64,
    pub justify: Lcr,
    pub title: bool,
}

impl TextBlock {
    /// 文字里的换行拆成「项 + 换行项」（TextBlock::add 的 boost::split）：`<words>` 原文带换行就是多行
    pub fn add(&mut self, text: &str, font: &Font, music: bool, nominal_size: Option<f64>, pad_before: Option<f64>) {
        for (i, s) in text.split('\n').enumerate() {
            if i > 0 {
                self.data.push(TextBlockItem { font: font.clone(), text: "\n".into(), dy: 0.0, music, superscript: 0.0, nominal_size: None, pad_before: None });
            }
            if !s.is_empty() {
                // `i === 0 && padBefore`：0 / NaN 不算给了
                let pad = pad_before.filter(|p| i == 0 && *p != 0.0 && !p.is_nan());
                self.data.push(TextBlockItem { font: font.clone(), text: s.to_owned(), dy: 0.0, music, superscript: 0.0, nominal_size, pad_before: pad });
            }
        }
    }

    pub fn width(&self, mc: &MeasureCtx) -> f64 {
        let mut res = 0.0;
        for it in &self.data {
            if it.text == "\n" {
                continue;
            }
            res += it.pad_before.unwrap_or(0.0) + it.font.measure_text(mc, &it.text);
        }
        res
    }

    /// 总高度；vec 收集每行行高（TextBlock::height(vector&)）。
    pub fn height(&self, mc: &MeasureCtx, mut vec: Option<&mut Vec<f64>>) -> f64 {
        let mut line_h: f64 = 0.0;
        let mut res = 0.0;
        for it in &self.data {
            if it.text == "\n" {
                if let Some(v) = vec.as_deref_mut() {
                    v.push(line_h);
                }
                res += line_h;
                line_h = 0.0;
                continue;
            }
            let fm = it.font.metrics(mc);
            line_h = js::max(line_h, fm.descent - fm.ascent);
        }
        if line_h > 0.0 {
            if let Some(v) = vec {
                v.push(line_h);
            }
            res += line_h;
        }
        res
    }

    pub fn text(&self) -> String {
        self.data.iter().map(|d| d.text.as_str()).collect()
    }
}

/// 小节文字块（`MeasureText extends TextBlock`）：块本身在 `block`。
#[derive(Clone, Debug)]
pub struct MeasureText {
    pub block: TextBlock,
    pub measure: PmId,
    pub offset: Fraction,
    pub staff: usize,
    pub ink: MarkInk,
    /// 指法跟随具体单音。和弦内排序、同拍多声部和倚音都不能用拍位反推来源。
    pub finger: Option<(ChordId, nota_score::NoteId)>,
    pub kind: &'static str,
    pub below: bool,
    pub mark_id: Option<u32>,
}

impl MeasureText {
    pub fn new(measure: PmId) -> MeasureText {
        MeasureText {
            block: TextBlock::default(),
            measure,
            offset: Fraction::int(0.0),
            staff: 0,
            ink: MarkInk::default(),
            finger: None,
            kind: "words",
            below: false,
            mark_id: None,
        }
    }
}

impl std::ops::Deref for MeasureText {
    type Target = TextBlock;
    fn deref(&self) -> &TextBlock {
        &self.block
    }
}
impl std::ops::DerefMut for MeasureText {
    fn deref_mut(&mut self) -> &mut TextBlock {
        &mut self.block
    }
}

impl<'d> StaffLayout<'d> {
    // ───────── LyricLayout ─────────

    pub fn lyric_staff(&self, _l: LyricId) -> f64 { 0.0 }
    pub fn lyric_halign(&self, _l: LyricId) -> Lcr { Lcr::Center }

    /// 解析后计算 xOffset/width（parser.cpp processLrc 尾部）。
    pub fn lyric_update_width(&mut self, l: LyricId) {
        let w_arr = self[l].width_info(self.mc);
        let mut dx = 0.0;
        let halign = self.lyric_halign(l);
        if halign == Lcr::Center {
            dx = -(w_arr[0] + w_arr[1] / 2.0);
            dx += self[self[l].chord].notehead_width(self.meta) / 2.0;
        } else if halign == Lcr::Right {
            dx = -(w_arr[0] + w_arr[1] + w_arr[2]);
        }
        let ly = &mut self[l];
        ly.x_offset = dx;
        ly.width = w_arr[0] + w_arr[1] + w_arr[2];
    }

    pub fn harmony_as_text(&self, h: HarmId, side: Option<AccidentalSide>) -> Vec<HarmonySeg> {
        nota_scene::chord::chord_text_segs(self[h].text, false, side)
    }
}
