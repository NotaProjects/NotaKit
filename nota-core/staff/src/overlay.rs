//! 简五对照的数字层。分行、拍位和声部位置均已在 StaffLayout 中确定。
mod beams;
mod signatures;

use crate::jprow::{accidental, beat_center, beats, center, digits, main_row, JpRow};
use crate::model::{ChordId, MeasId, NoteId, StaffLayout, SysId};
use crate::prims::{chord_group, translated};
use nota_scene::accidental::{AccidentalGlyph, AccidentalStyle, DigitRef};
use nota_scene::augdot::aug_dot_center;
use nota_scene::dash::{sustain_dash, DashStyle};
use nota_scene::dot::jp_dot;
use nota_scene::prims::{line_item, text_item};
use nota_scene::scene::Node;
use nota_scene::spacing::AccidentalStyleKind;
use nota_scene::stack::octave_dot_ys;
use nota_scene::text::Font;
use nota_scene::Env;
pub(crate) use signatures::header_room;

const BLACK: f64 = 0xff000000u32 as f64;

pub fn draw_jianpu_overlay(grp: &mut Node, score: &StaffLayout, sys: SysId, st: usize, m: MeasId) {
    let staff = &score[sys].staves[st];
    let Some(&md) = score[staff.part()].measures.get(score[m].index) else {
        return;
    };
    for band in &staff.bands {
        let mut voice = translated(0., band.offset);
        for &c in &score[md].chords {
            let ch = &score[c];
            if ch.voice_index != band.voice || ch.placeholder || ch.notes.is_empty() {
                continue;
            }
            if !ch.visible() {
                draw_blank(&mut voice, score, m, c);
            } else if ch.measure_rest && score[m].multi_rest > 1. {
                draw_multi_rest(&mut voice, score, m, c);
            } else {
                draw_chord(&mut voice, score, m, c);
            }
        }
        beams::draw_jp_beams(score, &mut voice, md, band.voice, &score.env());
        grp.push(voice);
    }
    if let Some(header) = signatures::draw(score, sys, st, m) {
        grp.push(header);
    }
}

fn draw_blank(grp: &mut Node, score: &StaffLayout, m: MeasId, c: ChordId) {
    let mi = &score[m];
    let mut col = chord_group(score[c].id);
    let h = score.mix_font().size;
    let (x, w) = if score[c].measure_rest {
        (
            (mi.data_pos + mi.data_end) / 2.,
            (mi.data_end - mi.data_pos - 20.).max(h * 0.6),
        )
    } else {
        (center(score, c), h * 0.6)
    };
    nota_scene::scene::build::blank_position(&mut col, x, main_row(score).y - h * 0.35, w, h * 0.8);
    grp.push(col);
}

fn draw_multi_rest(grp: &mut Node, score: &StaffLayout, m: MeasId, c: ChordId) {
    let mi = &score[m];
    let font = score.mix_font();
    let row = main_row(score);
    let y = (row.ink_top + row.ink_bottom) / 2.;
    let x = (mi.data_pos + mi.data_end) / 2.;
    let half = ((mi.data_end - mi.data_pos) * 0.35).min(font.size * 1.25);
    let num = mi.multi_rest.to_string();
    let small = font.with_size(font.size * 0.75);
    let mut col = chord_group(score[c].id);
    let left = x - small.measure_text(score.mc, &num) / 2.;
    col.push(text_item(
        &num,
        small,
        BLACK,
        left,
        y - 4.,
        false,
        &score.env(),
    ));
    col.push(line_item(x - half, y, x + half, y, 2.5, BLACK));
    for edge in [x - half, x + half] {
        col.push(line_item(edge, y - 5., edge, y + 5., 1.3, BLACK));
    }
    grp.push(col);
}

fn draw_chord(grp: &mut Node, score: &StaffLayout, m: MeasId, c: ChordId) {
    let ch = &score[c];
    let env = &score.env();
    let cx = if ch.measure_rest {
        score.measure_get_ent_pos(m, &ch.offset) + beat_center(score, c, ch.offset)
    } else {
        center(score, c)
    };
    if let Some(mark) = ch.repeat_mark() {
        if let Some(glyph) = nota_scene::scene::smufl::glyph_code(mark) {
            let mut col = chord_group(ch.id);
            let font = Font::new("Bravura", score.options.music_font.size);
            let offset = font.measure_text(env.mc, &glyph.to_string()) / 2.;
            col.push(text_item(
                &glyph.to_string(),
                font,
                BLACK,
                cx - offset,
                main_row(score).y,
                false,
                env,
            ));
            grp.push(col);
        }
        return;
    }
    // 字形随单音命中，增时线和减时线只跟随基准行。
    for (i, (n, row)) in digits(score, c).into_iter().enumerate() {
        let mut col = chord_group(ch.id);
        draw_digit(score, &mut col, n, cx, row, i == 0, env);
        if let Some(note) = score[n].note {
            col.data
                .get_or_insert_with(Default::default)
                .insert("noteId".into(), note.id.0.into());
        }
        grp.push(col);
    }
    let font = score.mix_font();
    let row = main_row(score);
    for &t in &ch.beat_slots {
        let x = score.measure_get_ent_pos(m, &t) + beat_center(score, c, t);
        if ch.rest() {
            let mut unit = chord_group(ch.id);
            let left = x - font.measure_text(score.mc, "0") / 2.;
            unit.push(text_item("0", font.clone(), BLACK, left, row.y, false, env));
            grp.push(unit);
        } else {
            let mid = (row.ink_top + row.ink_bottom) / 2.;
            // 增时线与独立简谱一样只延续前音，不新增可选的数字。
            grp.push(sustain_dash(
                x,
                mid,
                &DashStyle {
                    font: font.clone(),
                    color: BLACK,
                },
                env,
            ));
        }
    }
}

fn draw_digit(
    score: &StaffLayout,
    col: &mut Node,
    n: NoteId,
    cx: f64,
    row: JpRow,
    base: bool,
    env: &Env,
) {
    let ch = &score[score[n].chord];
    let text = score.note_number(n);
    let font = score.mix_font();
    let x = cx - font.measure_text(env.mc, &text) * row.scale / 2.;
    if let Some(kind) = accidental(score, n) {
        let eng = &score.options;
        let digit = DigitRef {
            font: font.clone(),
            text: text.clone(),
            x,
            y: row.y,
            scale: Some(row.scale),
        };
        let style = AccidentalStyle {
            music: eng.music_font.clone(),
            color: BLACK,
            meta: true,
            kind: AccidentalStyleKind::parse(&eng.accidental_style),
            scale: Some(eng.accidental_scale),
        };
        col.push(
            AccidentalGlyph::new(kind, &digit, &style, env).marked(score[n].parentheses_acc(), env),
        );
    }
    let font = font.with_size(font.size * row.scale);
    let ink = font.char_bound(env.mc, &text).offset(x, row.y);
    col.push(text_item(&text, font, BLACK, x, row.y, false, env));
    let octave = score.note_octave_jp(n);
    let beams = if base { ch.jp_beam_count() } else { 0. };
    for y in octave_dot_ys(octave, row.ink_top, row.ink_bottom, beams, &row.st) {
        col.push(jp_dot(
            (ink.left + ink.right) / 2.,
            y,
            row.st.dot_radius,
            BLACK,
        ));
    }
    if beats(ch) == 1 {
        for dot in 0..ch.dot() as u8 {
            let (x, y) = aug_dot_center(&ink, dot.into(), row.st.dot_radius, row.st.gap);
            col.push(jp_dot(x, y, row.st.dot_radius, BLACK));
        }
    }
}
