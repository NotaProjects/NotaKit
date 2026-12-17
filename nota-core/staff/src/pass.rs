//! 依据原谱拍位和强制断点计算横向间距、谱行及纵向避让。
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

mod reach;
use reach::{entry_reach, map_max};
use nota_projection::rhythm::{slot_width as auto_slot_width, MIN_SLOT as AUTO_MIN_SLOT, MEASURE_PAD};
mod columns;
use columns::auto_measure_slots;
mod tuplets;
use tuplets::{find_slot, spread_over, tuplet_span_width, tuplet_spans};
mod breaks;
use breaks::{auto_layout_widths, auto_lead, auto_natural_width, mid_attr_width};
mod justify;
use justify::{auto_justify_systems, squeezed_attr_gap, squeezed_pad, squeezed_slot};
mod position;
use position::auto_place_notes;
mod below;
mod lyrics;
use lyrics::auto_place_lyrics_y;
mod lines;
mod distances;
pub use distances::auto_staff_distances;

mod header;
use header::{auto_layout_header, auto_place_tuplets};
mod signatures;
use signatures::{key_change_width_calc, layout_attr, time_sig_width_calc};
mod anchors;
use anchors::{update_data_x_pos, update_ent_pos};
mod systems;
use systems::{build_systems_and_pages, default_distances};

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::tick::Fraction;
use nota_projection::base::js;
use nota_scene::syllable::latin_word_break;
use nota_scene::text::Font;
use nota_score::Flow;

use crate::model::*;

/// 节拍器的书写时值对应的 SMuFL 字形。
pub fn met_note_glyph(note_type: &str) -> String {
    let code = match note_type {
        "whole" => 0xe1d2,
        "half" => 0xe1d3,
        "eighth" => 0xe1d7,
        "16th" => 0xe1d9,
        "32nd" => 0xe1db,
        "64th" => 0xe1dd,
        "128th" => 0xe1df,
        _ => return gs("metNoteQuarterUp"),
    };
    char::from_u32(code).unwrap().to_string()
}

// ---------------- Layout pass ----------------

const AUTO_NOTE_PAD: f64 = 8.0; // 铺开音符时两端留白
const AUTO_LYRIC_SPACE: f64 = 6.0; // 相邻两个字之间至少留的空
const AUTO_HARMONY_SPACE: f64 = 8.0; // 相邻两个和弦符号之间至少留的空
/// 源谱版面档过满的行压到这么窄为止
const SQUEEZE_MIN_SLOT: f64 = 16.0;
/// 第二档的音符最小格
const HARD_MIN_SLOT: f64 = 13.0;
/// 第二档相邻两个字之间留的空
const HARD_LYRIC_SPACE: f64 = 2.0;
/// 第二档小节两头的留白（自然宽的两头合计 32 收到这么多）
const HARD_MEASURE_PAD: f64 = 12.0;
/// 墨迹右缘到下一个音（没有临时记号时）至少留的空
const INK_CLEAR: f64 = 3.0;
/// 自动铺排：符干朝下的和弦，临时记号离那根贴在符头左缘的干再多让这么多（`NoteEntry.layout` 的 `stemClear`，
/// 那根干记成边界）。只隔 1 时还原号的竖笔与干并成一根粗线（用户提的）。带坐标的原文不走这条。
const ACC_DOWNSTEM_CLEAR: f64 = 2.0;
/// 压缩时下一个音的临时记号离本拍位墨迹（多是符干）留的空；最紧一档 `TIGHT_ACC_CLEAR`。
/// 用户要求还原号别贴着前面的干，所以比没有临时记号时的 `INK_CLEAR` 宽。
const ACC_STEM_CLEAR: f64 = 5.0;
/// 第三档（最紧）：只剩一个符头宽、字可以贴字，小节两头留白收到 `TIGHT_MEASURE_PAD`、行首净空收到 `TIGHT_ATTR_GAP`。
/// 用户定：过密时宁可让音符挨近小节线、空间尽量均分。
const TIGHT_MIN_SLOT: f64 = 12.0;
const TIGHT_INK_CLEAR: f64 = 1.5;
const TIGHT_ACC_CLEAR: f64 = 3.5;
const TIGHT_MEASURE_PAD: f64 = 4.0;
/// 压紧的行里行首谱号调号右缘到首音的净空（自然宽 `AUTO_ATTR_GAP` 16 收到这么多）
const TIGHT_ATTR_GAP: f64 = 6.0;
const AUTO_GRACE_STEP: f64 = 14.0; // 倚音一个占多宽
/// 最靠近主音的那个倚音与主音之间再多留的空。取 8 时单颗倚音的符尾贴到主音符头上。
const AUTO_GRACE_GAP: f64 = 14.0;

/// 临时记号左缘离前一个音右缘至少留这么多（tenths）。自动铺排里各拍位的槽宽算进临时记号与左翻符头
/// 往左伸出的那截（`entry_reach`）：首音让出这截（从前升号贴着小节线），前一槽至少放得下
/// 「本拍墨迹右缘（符头、附点）+ 下一个音的那截 + 这道空」，这截过满时不压。
const AUTO_ACC_CLEAR: f64 = 4.0;
/// 一个附点（连同它前面的空）占的宽，tenths
const AUTO_DOT_STEP: f64 = 6.0;
/// 两个不同声部的音挨得再近也要留的距离
const AUTO_CROSS_VOICE_GAP: f64 = 12.0;

// 断行的代价（整体最优，见 autoLayoutWidths）
/// 在简谱没换行的地方断行
/// 跨过一处简谱换行（把两行并成一行）
/// 末行最多拉伸到自然宽的几倍
const LAST_LINE_MAX_STRETCH: f64 = 1.6;
const AUTO_LINE_GAP: f64 = 8.0; // 谱表下方最低处到松叶上缘的净空

const AUTO_TITLE_FS: f64 = 20.0; // pt
const AUTO_CREDIT_FS: f64 = 11.0; // pt
const AUTO_LYRIC_GAP: f64 = 10.0; // 音符/符干/弧最低点到首行歌词字顶的净空
const AUTO_LYRIC_STAFF_GAP: f64 = 20.0; // 谱表底线到首行歌词字顶至少留的距离
const AUTO_LYRIC_ROW: f64 = 22.0; // 相邻 verse 行距的下限
const AUTO_STAFF_GAP: f64 = 12.0; // 上一谱表最低处到下一谱表最高处的净空
const AUTO_ATTR_GAP: f64 = 16.0; // 行首小节谱号/调号/拍号右缘到首音符的额外净空

/// 节奏槽。`min`：槽宽里压不掉的那截；`hard` / `tight`：第二、三档的底
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub fixed: f64,
    pub offset: Fraction,
    pub nat: f64,
    pub slot: f64,
    pub min: f64,
    pub hard: f64,
    pub tight: f64,
}

/// 源谱版面档过满的行怎么压：`mode` 1 = 各槽 max(min, s·slot)；2 = 各槽 max(hard, s·slot)、两头留白收；
/// 3 = 各槽 max(tight, s·slot)、两头留白再收
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Squeeze {
    pub mode: u8,
    pub s: f64,
}

/// 节奏槽缓存与压缩档：按小节下标
#[derive(Clone, Debug, Default)]
pub struct PassCache {
    slots: Vec<Option<Vec<Slot>>>,
    squeeze: HashMap<usize, Squeeze>,
}

#[derive(Clone, Copy, Debug)]
struct Span {
    s: Fraction,
    e: Fraction,
}

#[derive(Clone, Copy, Debug)]
struct Reach {
    left: f64,
    right: f64,
    ink: f64,
}

#[derive(Clone, Copy, Debug)]
struct InkAt {
    offset: Fraction,
    left: f64,
    ink: f64,
}

#[derive(Clone, Copy, Debug)]
struct LyricPair {
    a: Fraction,
    b: Fraction,
    need: f64,
    hard: f64,
    tight: f64,
}

/// `x || 1`
fn or_one(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() {
        1.0
    } else {
        x
    }
}

/// 声部第 mi 小节（`part.measures[mi]`，可能没有）
fn pm_at(score: &StaffLayout, p: PartId, mi: usize) -> Option<PmId> {
    score[p].measures.get(mi).copied()
}

fn part_ids(score: &StaffLayout) -> Vec<PartId> {
    (0..score.parts.len()).map(PartId).collect()
}

/// `parseInt(num, 10) || 1` 减一、不小于 0（段号 → 第几行）
fn verse_index(num: &str) -> f64 {
    let n = js::parse_int(num, 10);
    let n = if n == 0.0 || n.is_nan() { 1.0 } else { n };
    js::max(0.0, n - 1.0)
}

/// 一个和弦前（`after` = 后）挨着的那串倚音：同声部同谱表、在元素流里紧挨着它的 grace 和弦，按离它由远到近排。
/// 自动铺排里倚音挨着主音排，主音前的槽宽留出这串倚音（`auto_measure_slots` 的 `grace_lead` / `grace_tail`）；
/// 倚音不进 `NoteEntry`，它的加线在渲染时按小号符头补画。
fn graces_of(score: &StaffLayout, md: PmId, ch: ChordId, after: bool) -> Vec<ChordId> {
    let list = &score[md].chords;
    let i: isize = list.iter().position(|&c| c == ch).map_or(-1, |p| p as isize);
    let mut out: Vec<ChordId> = Vec::new();
    let same = |c: ChordId| score[c].voice() == score[ch].voice();
    let is_after = |c: ChordId| score[c].after;
    if !after {
        let mut k = i - 1;
        while k >= 0 {
            let c = list[k as usize];
            k -= 1;
            if !same(c) {
                continue;
            }
            if !score[c].grace() || is_after(c) {
                break;
            }
            out.insert(0, c);
        }
    } else {
        let mut k = i + 1;
        while (k as usize) < list.len() {
            let c = list[k as usize];
            k += 1;
            if !same(c) {
                continue;
            }
            if !score[c].grace() || !is_after(c) {
                break;
            }
            out.push(c);
        }
    }
    out
}

/// 拍位与跨事件端点已在读入时确定。此处计算谱表顺序和几何。
pub fn finish_mixed_score(score: &mut StaffLayout, input: &[Flow], part_groups: Vec<PartGroup>, plan: &nota_projection::phrase::LinePlan) -> nota_score::Result<()> {
    // Staff order
    let mut ord = 0;
    for part in score.parts.iter_mut() {
        for st in part.staves.iter_mut() {
            st.order = ord;
            ord += 1;
        }
    }

    // processJpBeam
    for p in part_ids(score) {
        for k in 0..score[p].measures.len() {
            let md = score[p].measures[k];
            score.pm_process_jp_beam(md);
        }
    }

    // 各谱表组共用行首空间。断行和两端对齐都要扣除括号宽度，署名仍靠版心右缘。
    score.defaults.left_margin += part_groups.iter().map(|g| g.symbol.inset()).fold(0.0, f64::max);
    auto_layout_header(score);
    let breaks = auto_layout_widths(score, input, plan);
    build_systems_and_pages(score, input, &breaks);
    default_distances(score);
    auto_justify_systems(score);
    if score.score.music()?.measures.is_empty() {
        score.measures[0].width = score.defaults.page_width;
    }
    score.prepare_skylines()?;
    layout_attr(score);
    auto_place_notes(score);
    auto_place_tuplets(score);
    update_ent_pos(score);
    update_data_x_pos(score);
    lines::place_lines(score);
    below::place_below(score);
    auto_place_lyrics_y(score);
    auto_staff_distances(score);

    // Part groups
    score.part_groups = part_groups;
    Ok(())
}
