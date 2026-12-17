//! 简五对照共用和弦列。每个数字的位置都在所属声部的局部坐标中。
use crate::model::{ChordId, NoteId, PmId, StaffLayout};
use crate::tick::Fraction;
use nota_scene::accidental::{accidental_lead, accidental_rise, AccidentalKind};
use nota_scene::stack::{stack_bottom, stack_top, StackStyle};

mod band;
mod rhythm;
pub use band::VoiceBand;
pub use rhythm::{beat_slots, beats};

#[derive(Clone, Copy, Debug)]
pub struct JpRow {
    pub y: f64,
    pub scale: f64,
    pub ink_top: f64,
    pub ink_bottom: f64,
    pub st: StackStyle,
}

impl JpRow {
    fn shift(&mut self, dy: f64) {
        self.y += dy;
        self.ink_top += dy;
        self.ink_bottom += dy;
    }

    fn height(&self) -> f64 {
        self.ink_bottom - self.ink_top
    }

    pub fn top(&self, sl: &StaffLayout, n: NoteId, with_accidental: bool) -> f64 {
        let mut top = stack_top(self.ink_top, sl.note_octave_jp(n), &self.st);
        if let Some(kind) = accidental(sl, n).filter(|_| with_accidental) {
            top = top.min(
                self.ink_top - accidental_rise(kind, self.height(), sl.options.accidental_scale),
            );
        }
        top
    }

    pub fn bottom(&self, sl: &StaffLayout, n: NoteId, beams: f64) -> f64 {
        stack_bottom(self.ink_bottom, beams, -sl.note_octave_jp(n), &self.st)
    }
}

pub fn main_row(sl: &StaffLayout) -> JpRow {
    let font = sl.mix_font();
    let b = font.char_bound(sl.mc, "1");
    let d = font.char_bound(sl.mc, ".");
    let y = font.size;
    JpRow {
        y,
        scale: 1.0,
        ink_top: y + b.top,
        ink_bottom: y + b.bottom,
        st: StackStyle {
            gap: sl.options.stack_gap * b.height(),
            dot_radius: d.height() / 2.0,
            beam_width: sl.options.line_widths.jp_beam,
        },
    }
}

pub fn accidental(sl: &StaffLayout, n: NoteId) -> Option<AccidentalKind> {
    use AccidentalKind::*;
    let alt = sl[n].jp_accidental()?;
    Some(match alt as i8 {
        ..=-2 => DoubleFlat,
        -1 => Flat,
        0 => Natural,
        1 => Sharp,
        _ => DoubleSharp,
    })
}

pub fn beat_center(sl: &StaffLayout, c: ChordId, tick: Fraction) -> f64 {
    let ch = &sl[c];
    let m = sl[ch.measure].measure_info;
    if !ch.grace() {
        if let Some(&dx) = sl[m].mixed_centers.get(&tick) {
            return dx;
        }
    }
    ch.notehead_width(sl.meta) / 2.
}

/// 和弦中的二度、同度可能翻到符干另一侧。简谱整列跟随原始拍位，不跟着符头横移。
pub fn center(sl: &StaffLayout, c: ChordId) -> f64 {
    let ch = &sl[c];
    let anchor = ch
        .notes
        .iter()
        .copied()
        .find(|&n| !sl[n].flipped)
        .unwrap_or(ch.notes[0]);
    sl[anchor].x + beat_center(sl, c, ch.offset)
}

pub fn reach(sl: &StaffLayout, n: NoteId) -> [f64; 2] {
    let font = sl.mix_font();
    let ch = &sl[sl[n].chord];
    let x = beat_center(sl, sl[n].chord, ch.offset);
    let half = font.measure_text(sl.mc, &sl.note_number(n)) / 2.;
    let row = main_row(sl);
    let pitch = accidental(sl, n).map_or(0., |kind| {
        let brackets = if sl[n].parentheses_acc() {
            row.height() * 0.9
        } else {
            0.
        };
        accidental_lead(kind, row.height(), sl.options.accidental_scale) + brackets
    });
    let dots = ch.dot() * (row.st.gap + row.st.dot_radius * 2.);
    [x - half - pitch, x + half + dots]
}

/// 与独立简谱复用相同的音高顺序。保持同音的所有 NoteId，休止与节奏音可无源单音。
pub(crate) fn ordered(sl: &StaffLayout, c: ChordId) -> Vec<NoteId> {
    let ch = &sl[c];
    if ch.notes.len() < 2 {
        return ch.notes.clone();
    }
    let Some(event) = ch.event else {
        return ch.notes.clone();
    };
    nota_notation::stacked(event)
        .iter()
        .filter_map(|note| {
            ch.notes
                .iter()
                .copied()
                .find(|&n| sl[n].note.is_some_and(|p| p.id == note.id))
        })
        .collect()
}

/// 最低音保持在基准行。上方单音的低音点、下方单音的高音点都要计入间距。
pub fn digits(sl: &StaffLayout, c: ChordId) -> Vec<(NoteId, JpRow)> {
    let ch = &sl[c];
    let mut row = if ch.grace() {
        grace_row(sl, ch.measure, c)
    } else {
        main_row(sl)
    };
    let mut above = None;
    ordered(sl, c)
        .into_iter()
        .map(|n| {
            if let Some(ceiling) = above {
                row.shift(ceiling - row.st.gap * 1.4 - row.bottom(sl, n, 0.));
            }
            above = Some(row.top(sl, n, true));
            (n, row)
        })
        .collect()
}

/// 一组倚音共用一条缩小基线，避开同一声部主音的整列墨迹。
pub fn grace_row(sl: &StaffLayout, md: PmId, c: ChordId) -> JpRow {
    let main = main_row(sl);
    let sc = sl.options.jp_grace_scale;
    let st = StackStyle {
        gap: main.st.gap * sc,
        dot_radius: main.st.dot_radius * sc,
        beam_width: main.st.beam_width * sc,
    };
    let chords: Vec<_> = sl[md]
        .chords
        .iter()
        .copied()
        .filter(|&g| sl[g].voice() == sl[c].voice())
        .collect();
    let mut below = 0.0_f64;
    let mut top = main.ink_top;
    if let Some(i) = chords.iter().position(|&g| g == c) {
        let same = |g: ChordId| sl[g].grace() && sl[g].after == sl[c].after;
        let mut left = i;
        while left > 0 && same(chords[left - 1]) {
            left -= 1;
        }
        let mut end = i;
        while end < chords.len() && same(chords[end]) {
            let g = chords[end];
            for &n in &sl[g].notes {
                below = below.max(stack_bottom(
                    0.,
                    sl[g].jp_beam_count(),
                    -sl.note_octave_jp(n),
                    &st,
                ));
            }
            end += 1;
        }
        let host = if sl[c].after {
            left.checked_sub(1)
        } else {
            Some(end)
        };
        if let Some(&h) = host
            .and_then(|idx| chords.get(idx))
            .filter(|&&h| !sl[h].grace())
        {
            for (n, row) in digits(sl, h) {
                top = top.min(row.top(sl, n, true));
            }
        }
    }
    let ink_bottom = top - main.st.gap - below;
    let y = ink_bottom - (main.ink_bottom - main.y) * sc;
    JpRow {
        y,
        scale: sc,
        ink_top: ink_bottom - main.height() * sc,
        ink_bottom,
        st,
    }
}
