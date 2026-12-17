//! 画一个系统（原本从 musicpp model/render.cpp 移植）。**接口约定**：装页（`pages`）用下面三个。
//!
//! 输入：排好版的 [`StaffLayout`]；输出：场景节点（线、SMuFL 字形文字、路径）。单位 tenths。
//! 一律先画好子组再挂到父节点上；挂的时机决定子节点次序，次序是输出的一部分。

mod tremolo;
use tremolo::{draw_multi_rest, draw_tremolo, draw_tremolo_pair, draw_whole_tremolo, f4, tremolo_pair_of};
mod chord;
use chord::draw_chord_normal;
mod notes;
pub use notes::draw_notes_normal;
mod beams;
pub use beams::draw_beams;
mod spans;
pub use spans::ending_place;
use spans::{draw_ending, draw_lrc_extend, draw_slur, draw_tied, draw_tuplet};
mod lines;
mod lyrics;
pub use lyrics::{draw_harmony, draw_lrc, harmony_width_of};
mod text;
use text::draw_text_blocks;
mod signatures;
use signatures::{draw_clef, draw_key, draw_staff, draw_time};
mod barlines;
use barlines::{draw_barline, draw_part_groups};

use std::collections::HashSet;

use crate::tick::Fraction;
use nota_projection::base::geom::{Matrix33, Point};
use nota_projection::base::js;
use nota_projection::doc::BarStyle;
use nota_scene::arc::{slur_tie, ArcKind};
use nota_scene::arpeggio::arpeggio_group;
use nota_scene::barline::{BarlineGlyph, BarlineSpec, BarlineStyle};
use nota_scene::chord::{chord_text_segs, harmony_width, layout_harmony_segs, HarmonySeg};
use nota_scene::ending::{add_ending_bracket, EndingBracket, EndingLabel};
use nota_scene::hairpin::{hairpin_path, HairpinSpec};
use nota_scene::prims::{fill_rect, text_item};
use nota_scene::scene::build::Env;
use nota_scene::scene::{Edge, Identity, IdentityKind, Node};
use nota_scene::spacing::AccidentalSide;
use nota_scene::text::cjkpunct::{punct_class, PunctClass};
use nota_scene::text::{CompressMode, Font};
use nota_scene::tuplet::{TupletGlyph, TupletKind, TupletStyle};
use serde_json::{Map, Value};

use crate::model::{
    get_anchor, get_bbox, gs, is_glyph, js_max_of, js_min_of, mixed_slur_style, smufl_width, BarGlyph, BeamVal,
    ChordId, ClefSig, EndingId, GroupSymbol, HarmId, LegerLayout, LrcExtId, MeasId, Notation, PartId,
    PmId, PsRef, SlurId, StaffLayout, SysId, TiedId, TimeSig, TupletId, ARPEGGIO_LEAD,
};
use crate::overlay::draw_jianpu_overlay;
use crate::prims::{add_line, add_smufl, add_smufl_scaled, chord_group, translated, STAFF_SYSTEM};

const BLACK: f64 = 0xff000000u32 as f64;

/// 只填 `kind` 的身份标签
fn ident(kind: IdentityKind) -> Identity {
    Identity { kind, id: None, pass: None, verse: None, edge: None, measure: None, also: None, end: None, slot: None }
}

/// SMuFL breathMarkComma（U+E4CE）。
fn breath_comma() -> String {
    char::from_u32(0xe4ce).expect("码位").to_string()
}

fn accidental_side(score: &StaffLayout) -> Option<AccidentalSide> {
    AccidentalSide::parse(score.options.accidental_side.as_deref())
}

fn add_filled_quad(g: &mut Node, lx: f64, ly: f64, rx: f64, ry: f64, thick: f64) {
    let mut n = Node::path();
    let p = n.path_mut();
    p.fill = true;
    p.stroke = false;
    p.fill_color = BLACK;
    p.move_to(lx, ly);
    p.line_to(lx, ly + thick);
    p.line_to(rx, ry + thick);
    p.line_to(rx, ry);
    p.close();
    g.push(n);
}

/// 断奏楔（staccatissimo）照原谱画实心三角：宽 0.54 格、高 0.77 格，尖朝符头。
/// 不用 Bravura 的 `articStaccatissimo*` 字形：它的楔太瘦，印出来像一道竖线。
const WEDGE_W: f64 = 5.4;
const WEDGE_H: f64 = 7.7;
fn draw_staccatissimo(g: &mut Node, cx: f64, y: f64, above: bool) {
    let mut n = Node::path();
    let p = n.path_mut();
    p.fill = true;
    p.stroke = false;
    p.fill_color = BLACK;
    let base = if above { y - WEDGE_H } else { y + WEDGE_H };
    p.move_to(cx - WEDGE_W / 2.0, base);
    p.line_to(cx + WEDGE_W / 2.0, base);
    p.line_to(cx, y);
    p.close();
    g.push(n);
}

// -----------------------------------------------------------------------
// drawLineObjs（render.cpp::drawLineObjs）— span objects per part per system

fn draw_line_objs(score: &StaffLayout, container: &mut Node, sys: SysId, p: PartId, env: &Env) {
    let s = &score[sys];
    let mut grp = translated(0.0, s.ypos_part(p, 0));

    let part = &score[p];
    let first_stf = &part.staves[0];
    let t = score[s.measures[0]].offset;
    let nota = first_stf.get_notation(&t);
    let mixed = nota == Notation::Mixed;

    // 五线谱弧线按符头定位。数字弧线在源声部的局部坐标中避让。
    for &sl in &part.slurs {
        draw_slur(score, sys, &mut grp, sl, Some(Notation::Normal), env);
    }
    for &obj in &part.tied {
        draw_tied(score, sys, &mut grp, obj, Some(Notation::Normal), env);
    }
    if let Some(st) = s.staves.iter().find(|st| st.part() == p && st.staff_visible) {
        for band in &st.bands {
            let mut lane = translated(0., band.offset);
            for &sl in &part.slurs {
                if score[score.slur_start_chord(sl)].voice_index == band.voice {
                    draw_slur(score, sys, &mut lane, sl, Some(Notation::JianPu), env);
                }
            }
            for &tie in &part.tied {
                if score[score.tied_start_chord(tie)].voice_index == band.voice {
                    draw_tied(score, sys, &mut lane, tie, Some(Notation::JianPu), env);
                }
            }
            if !lane.k.is_empty() {
                grp.push(lane);
            }
        }
    }

    if nota != Notation::JianPu {
        for &ext in &part.lrc_extends {
            draw_lrc_extend(score, sys, &mut grp, ext);
        }
    }

    for &obj in &part.tuplets {
        let sp = &score[obj].span;
        if !score.sys_overlap(sys, sp) {
            continue;
        }
        if score.sys_contains(sys, &sp.start_tick) && score.sys_contains(sys, &sp.end_tick) {
            draw_tuplet(score, &mut grp, obj, env);
        }
    }

    for staff in s.staves.iter().filter(|st| st.part() == p) {
        for segment in &staff.lines {
            lines::draw_segment(score, &mut grp, segment, env);
        }
    }

    for &obj in &part.endings {
        // 跨系统的房按系统裁段画
        if score.sys_overlap(sys, &score[obj].span) {
            draw_ending(score, &mut grp, obj, sys, mixed, env);
        }
    }
    container.push(grp);
}

// -----------------------------------------------------------------------
// drawSysStaff

fn draw_sys_staff(score: &StaffLayout, container: &mut Node, sys: SysId, k: usize, ypos: f64, env: &Env) {
    let eng = &score.options;
    let s = &score[sys];
    let st = &s.staves[k];
    let psr = st.part_staff;
    let ps = score.part_staff(psr);

    draw_staff(score, container, psr, st.staff_lines, 10.0 * st.staff_scale, ypos, score.sys_width(sys));

    let mut xpos = 0.0;
    let last_m = s.measures[s.measures.len() - 1];
    for &mid in &s.measures {
        let m = &score[mid];
        let mut grp = translated(xpos, ypos);

        let nota = ps.get_notation(&m.offset);
        let is_jp = nota == Notation::JianPu;
        let nsys = mid == s.measures[0];

        if (nsys || ps.clef_change(&m.offset)) && !is_jp {
            if let Some(cp) = m.clef_pos {
                let mut clef = Node::group();
                clef.add_class(&format!("nk-clef-{}-{}", m.source_index(), ps.part.0));
                let pm = score[ps.part].measures[m.index];
                if let Some(mark) = score[pm].clefs.get(&Fraction::default()) {
                    clef.add_class(&format!("nk-clef-mark-{}", mark.id.0));
                }
                draw_clef(&ps.get_clef(&m.offset), &mut clef, cp, eng.music_font.size, 1.0, env);
                grp.push(clef);
            }
        }
        // 行首与行中转调两种情形画法相同
        if !is_jp && m.key_pos.is_some() && (nsys || ps.key_change(&m.offset)) {
            draw_key(score, &mut grp, mid, psr, m.key_pos.unwrap_or(0.0) - m.sib_key_offset, env);
        }
        if ps.time_change(&m.offset) && !is_jp {
            if let Some(tp) = m.time_pos {
                draw_time(score, &mut grp, mid, psr, tp, env);
            }
        }

        // trailing clef/key/time for next system
        if mid == last_m {
            let mut end_pos = m.width;
            if s.time_change_width > 0.0 && m.index + 1 < score.measures.len() {
                // 预告拍号自身只退它的宽度
                end_pos -= s.time_change_width;
                let next = MeasId(m.index + 1);
                if !is_jp {
                    draw_time(score, &mut grp, next, psr, end_pos, env);
                }
            }
            if s.key_change_width > 0.0 && m.index + 1 < score.measures.len() {
                // 5 tenths 是小节线与预告属性之间的空隙，不属于调号宽度：已在数据区和小节线位置（draw_barline）里预留，这里不再重复扣
                end_pos -= s.key_change_width;
                let next = MeasId(m.index + 1);
                if !is_jp {
                    draw_key(score, &mut grp, next, psr, end_pos, env);
                }
            }
        }

        // notes, beams, lyrics, harmony
        if !is_jp {
            if let Some(&md) = score[ps.part].measures.get(m.index) {
                draw_notes_normal(score, &mut grp, md, ps.sub_index, env);
                draw_beams(score, &mut grp, md, ps.sub_index, eng.grace_size);
                draw_lrc(score, &mut grp, md, ps.sub_index, env);
                draw_harmony(score, &mut grp, md, ps.sub_index, score.scaling, nota == Notation::Mixed, env);
                draw_text_blocks(score, &mut grp, md, ps.sub_index);
            }
        }

        if nota == Notation::Mixed {
            draw_jianpu_overlay(&mut grp, score, sys, k, mid);
        }

        container.push(grp);
        xpos += m.width;
    }
}

// -----------------------------------------------------------------------
// drawSystem

/// 只返回系统节点，由调用方改完矩阵再挂到页上
pub fn draw_system(score: &StaffLayout, sys: SysId) -> Node {
    let env = score.env();
    let env = &env;
    let s = &score[sys];
    let mut res = Node::group();

    let mut ypos = 0.0;
    let mut top: Option<f64> = None;
    for (k, st) in s.staves.iter().enumerate() {
        if !st.staff_visible {
            continue;
        }
        ypos += st.distance;
        let mixed_top = ypos + st.bands.first().map_or(0., |b| b.top);
        top.get_or_insert(mixed_top);
        let name = &score[st.part_staff.part].name;
        if !name.is_empty() {
            let font = Font::new(score.options.word_font.clone(),20.);
            let width = font.measure_text(score.mc,name);
            let factor = ((score.defaults.left_margin - 42.).max(1.) / width).min(1.);
            res.push(text_item(name, font.with_size(20.*factor), BLACK,
                -width*factor-38., ypos+st.height()/2.+7.*factor, false, env));
        }
        draw_sys_staff(score, &mut res, sys, k, ypos, env);
        ypos += st.height();
    }
    // 身份标签（与简谱同一套，编辑器播放线、点选、可视化编辑经身份索引认）：系统组带 `system`、data 记谱表带上下沿；
    // 歌词字（`syllable`，段号是源段号）、弧（`slur`）、小节线（`barline` + 全曲小节下标）同样挂标签，不加类名、不包组，SVG 输出不变
    res.add_class(STAFF_SYSTEM);
    res.id = Some(ident(IdentityKind::System));
    let mut d = Map::new();
    if let (Some(&first), Some(&last)) = (s.measures.first(), s.measures.last()) {
        d.insert("firstBar".into(), Value::from(score[first].source_index() + 1));
        d.insert("lastBar".into(), Value::from(score[last].source_index() + 1));
    }
    if s.time_change_width > 0.0 {
        d.insert("courtesyTime".into(), Value::Bool(true));
    }
    d.insert("top".into(), Value::from(top.unwrap_or(0.0)));
    d.insert("bottom".into(), Value::from(ypos));
    res.data = Some(d);

    draw_barline(score, &mut res, sys, env);
    draw_part_groups(score, &mut res, sys, env);
    for pi in 0..score.parts.len() {
        draw_line_objs(score, &mut res, sys, PartId(pi), env);
    }
    res
}

/// `endingPlace` 的结果
#[derive(Clone, Copy, Debug)]
pub struct EndingPlace {
    pub left: f64,
    pub right: f64,
    pub y_pos: Option<f64>,
    pub starts_here: bool,
    pub ends_here: bool,
}
