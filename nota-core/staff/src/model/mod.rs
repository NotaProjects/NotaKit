//! 五线谱引擎（混排）的**版面态**（原本从 musicpp model/model.hpp + model.cpp 移植）。
//! 单位：tenths（五线谱高 40，线距 10），y 向下，五线谱顶线 y=0。
//! 横向位置由时间列与墨迹约束共同确定。
//!
//! **这里不是模型**：根对象 [`StaffLayout`] 与各版面节点只存引擎自己算出来的东西
//! （坐标、符干、符杠、系统与页、按 tick 查的谱号/调号/拍号索引），通过对象引用访问 NotaScore。
//!
//! 节点互指一律用下标（见 crate 文档）：节点放在 [`StaffLayout`] 的各张表里，`sl[id]` 取节点；
//! 节点自己答得了的写成节点方法，要顺着父指针、别的表去查的写成 `StaffLayout::{节点}_{方法}`。

// 写法是先声明后分支赋值、按下标走谱表，与移植来源逐行对得上
#![allow(clippy::needless_late_init, clippy::needless_range_loop)]

mod arc;
mod articulations;
mod beam;
mod chord;
mod entry;
mod heads;
mod measure;
mod part;
mod stem;
mod sys;
mod text;
mod mark_ink;

pub use arc::*;
pub use beam::*;
pub use chord::*;
pub use entry::*;
pub use measure::*;
pub use part::*;
pub use sys::*;
pub use text::*;
pub use mark_ink::*;

use crate::tick::Fraction;
use nota_projection::base::js;
use nota_score::NotaScore;
use nota_scene::scene::build::Env;
use nota_scene::scene::smufl::{GlyphBBox, MetaData};
use nota_scene::style::staff::MixedOptions;
use nota_scene::text::{Font, MeasureCtx};

// ───────────────────────── 字形与小工具 ─────────────────────────

/// SMuFL 字形名 → 码位（`GlyphCodes.xxx`）。名字写错是编程错误，panic。
pub fn gc(name: &str) -> char {
    nota_scene::scene::smufl::glyph_code(name).unwrap_or_else(|| panic!("没有这个 SMuFL 字形名：{name}"))
}

/// SMuFL 字形名 → 一个字的串。
pub fn gs(name: &str) -> String {
    gc(name).to_string()
}

/// 串是不是恰好这一个字形。
pub fn is_glyph(s: &str, name: &str) -> bool {
    let mut it = s.chars();
    matches!((it.next(), it.next()), (Some(c), None) if c == gc(name))
}

/// `meta.getBBox(glyph)`：串整个当一个码位查。多字、空串、元数据里没有的码位回 None（调用方都按没有盒兜：宽 0、不挪），
/// 不 panic——字形串可能来自文件里的记号（wasm 里 panic 弄坏整个实例）。
pub fn get_bbox<'m>(meta: &'m MetaData, glyph: &str) -> Option<&'m GlyphBBox> {
    let mut it = glyph.chars();
    match (it.next(), it.next()) {
        (Some(c), None) => meta.bbox(c).ok().flatten(),
        _ => None,
    }
}

/// `meta.getAnchor(glyph)`：认不得给 None（不 panic）。
pub fn get_anchor<'m>(meta: &'m MetaData, glyph: &str) -> Option<&'m nota_scene::scene::smufl::GlyphAnchor> {
    let mut it = glyph.chars();
    match (it.next(), it.next()) {
        (Some(c), None) => meta.anchor(c),
        _ => None,
    }
}

/// JS 比较函数的回值 → 排序（`a - b` 一类，NaN 当相等）。
pub fn cmp_num(d: f64) -> std::cmp::Ordering {
    js::ordering(d)
}

/// `Math.max(...xs)`（空 = -Infinity）。
pub fn js_max_of(xs: impl IntoIterator<Item = f64>) -> f64 {
    xs.into_iter().fold(f64::NEG_INFINITY, js::max)
}

/// `Math.min(...xs)`（空 = Infinity）。
pub fn js_min_of(xs: impl IntoIterator<Item = f64>) -> f64 {
    xs.into_iter().fold(f64::INFINITY, js::min)
}

pub fn f_lt(a: &Fraction, b: &Fraction) -> bool {
    a.compare_to(b) < 0
}
pub fn f_le(a: &Fraction, b: &Fraction) -> bool {
    a.compare_to(b) <= 0
}
pub fn f_gt(a: &Fraction, b: &Fraction) -> bool {
    a.compare_to(b) > 0
}
pub fn f_ge(a: &Fraction, b: &Fraction) -> bool {
    a.compare_to(b) >= 0
}
pub fn f_eq(a: &Fraction, b: &Fraction) -> bool {
    a.compare_to(b) == 0
}

#[derive(Clone, Debug)]
pub struct TickEntry<T> {
    pub t: Fraction,
    pub v: T,
}

/// map<rational,T>：按 Fraction 排序的 map，getAt = upper_bound 前驱（floor 查找）。
#[derive(Clone, Debug)]
pub struct TickMap<T> {
    pub entries: Vec<TickEntry<T>>,
}

impl<T> Default for TickMap<T> {
    fn default() -> Self {
        TickMap { entries: Vec::new() }
    }
}

impl<T> TickMap<T> {
    pub fn set(&mut self, t: Fraction, v: T) {
        match self.entries.binary_search_by_key(&t, |e| e.t) {
            Ok(i) => self.entries[i].v = v,
            Err(i) => self.entries.insert(i, TickEntry { t, v }),
        }
    }

    /// 当前拍位或它之前最近一次变更的值。
    pub fn get_at(&self, t: &Fraction) -> Option<&T> {
        let pos = self.entries.partition_point(|e| e.t <= *t);
        Some(&self.entries[pos.checked_sub(1)?].v)
    }

    pub fn change_at(&self, t: &Fraction) -> bool {
        self.entries.binary_search_by_key(t, |e| e.t).is_ok()
    }

    pub fn size(&self) -> usize {
        self.entries.len()
    }
    pub fn last(&self) -> Option<&TickEntry<T>> {
        self.entries.last()
    }
}

// ---------------- 谱号/调号/拍号/记谱法 ----------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Notation {
    #[default]
    Normal,
    Shape,
    JianPu,
    Mixed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClefSig {
    /// SMuFL 字形（一个字）
    pub sign: String,
    /// 谱号落在第几线（下起）。缺省是高音谱号的第二线——没写谱号的谱（`.jpwabc`、文本谱转来的）
    /// 落到 `getClef` 的缺省值上，原先给 0，谱号整个往下掉两格（061《坚固保障》混排）。
    pub line: f64,
}

impl Default for ClefSig {
    fn default() -> Self {
        ClefSig { sign: gs("gClef"), line: 2.0 }
    }
}

impl ClefSig {
    /// 顶线（第五线）的 writtenPitch（octave*7+step 序数）。G 谱号顶线 F5=38。
    pub fn top_pitch(&self) -> f64 {
        let s = self.sign.as_str();
        if is_glyph(s, "unpitchedPercussionClef1") || is_glyph(s, "gClef") {
            38.0
        } else if is_glyph(s, "gClef8vb") {
            31.0
        } else if is_glyph(s, "fClef") {
            26.0
        } else if is_glyph(s, "cClef") {
            32.0 - (self.line - 3.) * 2.
        } else {
            // 认不得的谱号：兜底，不报错
            38.0
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeySig {
    pub tonic_degree: Option<String>,
    pub spelling: Option<String>,
    pub fifths: f64,
    pub cancel: f64,
}

/// model.cpp::accidentalSym — acc 取 -1/0/1，csym 时用小号字形。
pub fn accidental_sym(acc: f64, csym: bool) -> String {
    if csym {
        if acc == 1.0 {
            return gs("csymAccidentalSharp");
        }
        if acc == -1.0 {
            return gs("csymAccidentalFlat");
        }
        return gs("csymAccidentalNatural");
    }
    if acc == 2.0 { return gs("accidentalDoubleSharp"); }
    if acc == -2.0 { return gs("accidentalDoubleFlat"); }
    if acc == 1.0 {
        return gs("accidentalSharp");
    }
    if acc == -1.0 {
        return gs("accidentalFlat");
    }
    gs("accidentalNatural")
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimeSig {
    pub label: Option<String>,
    pub beats: f64,
    pub beat_type: f64,
    pub symbol: bool,
}

impl Default for TimeSig {
    fn default() -> Self {
        TimeSig { label: None, beats: 4.0, beat_type: 4.0, symbol: false }
    }
}

/// `String(t)` 的每个数字换成从 `zero` 起的字形（`TimeSig.makeNumber` / `Tuplet.makeNumber`）。
/// 非数字字符（`-`、`.`）也按 `zero + 码位 − 48` 算（落到别的码位上，不另处理）。
pub fn glyph_digits(zero: char, t: f64) -> String {
    let z = zero as u32 as i64;
    js::num_to_string(t)
        .chars()
        .map(|c| {
            let cp = z + c as u32 as i64 - 48;
            // String.fromCharCode：按 16 位截
            let u = (cp as u32) & 0xffff;
            char::from_u32(u).unwrap_or('\u{fffd}')
        })
        .collect()
}

impl TimeSig {
    pub fn make_number(t: f64) -> String {
        glyph_digits(gc("timeSig0"), t)
    }
    pub fn width(fm: &MetaData, t: f64) -> f64 {
        let mut res = 0.0;
        for g in TimeSig::make_number(t).chars() {
            res += smufl_width(fm, &g.to_string());
        }
        res
    }
}

// ---------------- SMuFL 度量（FontMeta，metadata 单位×10 转 tenths） ----------------

pub fn smufl_width(fm: &MetaData, glyph: &str) -> f64 {
    match get_bbox(fm, glyph) {
        None => 0.0,
        Some(b) => (b.ne[0] - b.sw[0]) * 10.0,
    }
}
pub fn smufl_top(fm: &MetaData, glyph: &str) -> f64 {
    get_bbox(fm, glyph).map_or(0.0, |b| b.ne[1] * 10.0)
}
pub fn smufl_bottom(fm: &MetaData, glyph: &str) -> f64 {
    get_bbox(fm, glyph).map_or(0.0, |b| b.sw[1] * 10.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XY {
    pub x: f64,
    pub y: f64,
}

/// 挖角锚点（`cutOutNE` / `cutOutNW` / `cutOutSE` / `cutOutSW`），×10 转 tenths。
pub fn smufl_cut_out(fm: &MetaData, glyph: &str, which: &str) -> Option<XY> {
    let an = get_anchor(fm, glyph)?;
    let pt = an.get(which)?;
    Some(XY { x: pt[0] * 10.0, y: pt[1] * 10.0 })
}

// ---------------- Staff（per-staff 谱号/调号/拍号/记谱法时间线） ----------------

#[derive(Clone, Debug)]
pub struct PartStaff {
    pub part: PartId,
    pub sub_index: usize,
    pub order: usize,
    pub key: TickMap<KeySig>,
    pub clef: TickMap<ClefSig>,
    pub time: TickMap<TimeSig>,
    pub notation: TickMap<Notation>,
}

impl PartStaff {
    pub fn new(part: PartId, sub_index: usize) -> PartStaff {
        let mut notation = TickMap::default();
        notation.set(Fraction::int(0.0), Notation::Normal);
        PartStaff { part, sub_index, order: 0, key: TickMap::default(), clef: TickMap::default(), time: TickMap::default(), notation }
    }
    pub fn get_top_pitch(&self, t: &Fraction) -> f64 {
        self.get_clef(t).top_pitch()
    }
    pub fn get_clef(&self, t: &Fraction) -> ClefSig {
        self.clef.get_at(t).cloned().unwrap_or_default()
    }
    pub fn get_key(&self, t: &Fraction) -> KeySig {
        self.key.get_at(t).cloned().unwrap_or_default()
    }
    pub fn get_time(&self, t: &Fraction) -> TimeSig {
        self.time.get_at(t).cloned().unwrap_or_default()
    }
    pub fn get_notation(&self, t: &Fraction) -> Notation {
        self.notation.get_at(t).copied().unwrap_or(Notation::Normal)
    }
    pub fn clef_change(&self, t: &Fraction) -> bool {
        self.clef.change_at(t)
    }
    pub fn key_change(&self, t: &Fraction) -> bool {
        self.key.change_at(t)
    }
    pub fn time_change(&self, t: &Fraction) -> bool {
        self.time.change_at(t)
    }
}

/// 谱表的身份：所属声部与声部内第几行谱。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PsRef {
    pub part: PartId,
    pub sub: usize,
}

// ───────────────────────── 下标 ─────────────────────────

macro_rules! ids {
    ($($(#[$m:meta])* $name:ident => $field:ident : $ty:ty;)*) => {
        $(
            $(#[$m])*
            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
            pub struct $name(pub usize);

            impl<'d> std::ops::Index<$name> for StaffLayout<'d> {
                type Output = $ty;
                fn index(&self, i: $name) -> &Self::Output {
                    &self.$field[i.0]
                }
            }
            impl<'d> std::ops::IndexMut<$name> for StaffLayout<'d> {
                fn index_mut(&mut self, i: $name) -> &mut Self::Output {
                    &mut self.$field[i.0]
                }
            }
        )*
    };
}

ids! {
    /// 声部（`PartLayout`）
    PartId => parts: PartLayout;
    /// 全局小节（`MeasureLayout`）
    MeasId => measures: MeasureLayout;
    /// 声部内一小节（`PartMeasureLayout`）
    PmId => part_measures: PartMeasureLayout;
    ChordId => chords: ChordLayout<'d>;
    NoteId => notes: NoteLayout<'d>;
    EntryId => entries: NoteEntry;
    LyricId => lyrics: LyricLayout<'d>;
    HarmId => harmonies: HarmonyLayout<'d>;
    /// 小节文字块（`MeasureText`）
    TextId => texts: MeasureText;
    BeamId => beams: BeamGroup;
    SysId => systems: Sys;
    PageId => pages: MPage;
    SlurId => slurs: Slur;
    TiedId => tieds: Tied;
    TupletId => tuplets: Tuplet;
    EndingId => endings: Ending;
    ArpegId => arpeggiates: Arpeggiate;
    LrcExtId => lrc_extends: LrcExtend;
}

// ---------------- 选项 / Defaults / Score ----------------

/// MusicXML 生态惯用的 `<scaling>`：7mm 对 40 tenths，折成 pt / tenths。缺 `<scaling>` 时按它。
/// 从前 `StaffLayout.scaling` 初值是 1、缺省回退永远不触发，文本格式派生与识别出的谱一切按 pt 给的字号（和弦、标题）
/// 只有应有的一半。带 `<scaling>` 的谱不受影响。
pub const DEFAULT_SCALING: f64 = (7.0 * 72.0) / 25.4 / 40.0;

pub use nota_scene::style::staff::JP_FONT_FAMILY;

#[derive(Clone, Debug, PartialEq)]
pub struct MixedDefaults {
    pub page_width: f64,
    pub page_height: f64,
    pub left_margin: f64,
    pub right_margin: f64,
    pub top_margin: f64,
    pub bottom_margin: f64,
    pub word_font: Font,
    /// 谱里给了 `<defaults><word-font font-size>`：没写字号的 `<words>` 照它（不然按 16pt）
    pub word_font_given: bool,
    pub lyric_font: Font,
    pub music_text_font: Font,
}

impl Default for MixedDefaults {
    fn default() -> Self {
        MixedDefaults {
            page_width: 1200.0,
            page_height: 1697.0,
            left_margin: 85.0,
            right_margin: 85.0,
            top_margin: 85.0,
            bottom_margin: 85.0,
            word_font: Font::new("Times New Roman", 20.0),
            word_font_given: false,
            lyric_font: Font::new("Times New Roman", 20.0),
            music_text_font: Font::new("Bravura Text", 20.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScoreCredit {
    pub page: f64,
    pub text: String,
    pub r#type: Option<String>,
    pub x: f64,
    pub y: f64,
    pub justify: Lcr,
    pub font_size: f64,
    /// `<credit-words font-family / font-weight>`；没写就是歌词字体
    pub family: Option<String>,
    pub bold: Option<bool>,
    /// `default-y` 是字顶 / 中线 / 底（缺省是基线）：`top` / `middle` / `bottom`
    pub valign: Option<String>,
}

/// 页面文字（`PageText extends TextBlock`）。
pub type PageText = TextBlock;

#[derive(Clone, Debug, Default)]
pub struct MPage {
    pub width: f64,
    pub height: f64,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
    pub systems: Vec<SysId>,
    pub texts: Vec<PageText>,
}

impl MPage {
    pub fn new_text(&mut self) -> &mut PageText {
        self.texts.push(TextBlock::default());
        self.texts.last_mut().expect("刚放进去")
    }
}

/// 根对象。各张表见 `ids!`；`parts` / `measures` / `systems` 的次序就是谱面次序。
pub struct StaffLayout<'d> {
    pub score: &'d NotaScore,
    pub mixed: bool,
    /// SMuFL 元数据
    pub meta: &'d MetaData,
    /// 量字
    pub mc: &'d MeasureCtx<'d>,
    /// 题下经文（及出处），自动铺排的页眉排在标题下（`autoLayoutHeader`）
    pub scripture: Vec<String>,
    /// 版面单位换算：pt / tenths（`<scaling>` 算出）。没写 `<scaling>` 取 MusicXML 惯用的 7mm/40tenths
    pub scaling: f64,

    pub parts: Vec<PartLayout>,
    pub measures: Vec<MeasureLayout>,
    pub part_measures: Vec<PartMeasureLayout>,
    pub chords: Vec<ChordLayout<'d>>,
    pub notes: Vec<NoteLayout<'d>>,
    pub entries: Vec<NoteEntry>,
    pub lyrics: Vec<LyricLayout<'d>>,
    pub harmonies: Vec<HarmonyLayout<'d>>,
    pub texts: Vec<MeasureText>,
    pub beams: Vec<BeamGroup>,
    pub systems: Vec<Sys>,
    pub pages: Vec<MPage>,
    pub slurs: Vec<Slur>,
    pub tieds: Vec<Tied>,
    pub tuplets: Vec<Tuplet>,
    pub endings: Vec<Ending>,
    pub arpeggiates: Vec<Arpeggiate>,
    pub lrc_extends: Vec<LrcExtend>,
    pub part_groups: Vec<PartGroup>,

    pub signature_font: Font,
    pub options: MixedOptions,
    /// 页面与字体缺省值（tenths）
    pub defaults: MixedDefaults,
    /// 排好的标题块（原谱没有坐标时由 `autoLayoutHeader` 重排）
    pub credits: Vec<ScoreCredit>,
    /// `updateDataXPos` 跑过了（文字块的 x 已加上拍位）
    pub data_x_placed: bool,
    /// 长图：不分页，页高由内容定
    pub long_image: bool,
    /// 版面 pass 的节奏槽缓存与压缩档（按小节下标，见 [`crate::pass::PassCache`]）
    pub pass_cache: crate::pass::PassCache,
}

impl<'d> StaffLayout<'d> {
    pub fn new(options: MixedOptions, score: &'d NotaScore, mixed: bool, meta: &'d MetaData, mc: &'d MeasureCtx<'d>) -> StaffLayout<'d> {
        StaffLayout {
            score,
            mixed,
            meta,
            mc,
            scripture: Vec::new(),
            scaling: DEFAULT_SCALING,
            parts: Vec::new(),
            measures: Vec::new(),
            part_measures: Vec::new(),
            chords: Vec::new(),
            notes: Vec::new(),
            entries: Vec::new(),
            lyrics: Vec::new(),
            harmonies: Vec::new(),
            texts: Vec::new(),
            beams: Vec::new(),
            systems: Vec::new(),
            pages: Vec::new(),
            slurs: Vec::new(),
            tieds: Vec::new(),
            tuplets: Vec::new(),
            endings: Vec::new(),
            arpeggiates: Vec::new(),
            lrc_extends: Vec::new(),
            part_groups: Vec::new(),
            signature_font: if options.jp_key_jianpu_font {
                options.jianpu_font.clone()
            } else {
                options.mix_font()
            },
            options,
            defaults: MixedDefaults::default(),
            credits: Vec::new(),
            data_x_placed: false,
            long_image: false,
            pass_cache: crate::pass::PassCache::default(),
        }
    }

    /// 量字与 SMuFL 元数据合起来（画图元用）。
    pub fn env(&self) -> Env<'d> {
        Env { mc: self.mc, meta: Some(self.meta) }
    }

    /// 谱表上那层简谱用的字（`options.mixFont`）。
    pub fn mix_font(&self) -> Font {
        self.options.mix_font()
    }

    pub fn title(&self) -> String {
        self.score.title.as_deref().unwrap_or_default().trim().to_owned()
    }

    pub fn new_part(&mut self) -> PartId {
        let id = PartId(self.parts.len());
        self.parts.push(PartLayout::default());
        id
    }

    pub fn new_measure(&mut self) -> MeasId {
        let id = MeasId(self.measures.len());
        let m = MeasureLayout { index: self.measures.len(), ..MeasureLayout::default() };
        self.measures.push(m);
        id
    }

    pub fn num_measures(&self) -> usize {
        self.measures.len()
    }

    /// 谱表对象。
    pub fn part_staff(&self, r: PsRef) -> &PartStaff {
        &self.parts[r.part.0].staves[r.sub]
    }
}
