//! 独立指示按小节与精确拍位插值，在音符层外绘制，避免空位命中框被文字撑大。
mod run;
use super::{
    band::VoiceBand,
    vertical::{entry_top, note_ink_bottom},
};
use crate::{
    grid::JianpuGrid,
    ink::Ink,
    model::PlacedItem,
    notation::{Label, LabelAt},
    view::LRow,
};
use nota_projection::view::ast::MusicElement;
use nota_score::Fraction;

pub(super) fn target(label: &Label, items: &[PlacedItem], width: f64) -> Option<f64> {
    if let LabelAt::Event(i) = label.at {
        return items.iter().find(|it| it.src_index == i as i64).map(|it| {
            if it.slot.answer.is_some() {
                it.x - it.advance / 2.
            } else {
                it.x
            }
        });
    }
    let i = items.iter().position(|it| {
        it.slot.measure == label.measure && !matches!(it.element, MusicElement::Barline(_))
    })?;
    let notes = &items[i..];
    let n = notes
        .iter()
        .position(|it| matches!(it.element, MusicElement::Barline(_)))
        .unwrap_or(notes.len());
    let end = notes.get(n).map_or(width, |it| it.x);
    let LabelAt::Beat(beat) = label.at else {
        return Some(if matches!(label.at, LabelAt::End) {
            end
        } else {
            notes[0].x
        });
    };
    let left = if i > 0 { items[i - 1].x } else { 0. };
    if n == 1 && matches!(&notes[0].element, MusicElement::Note(n) if n.hidden) {
        return Some(match notes[0].slot.length {
            Some(until) => interpolate(left, end, Fraction::ZERO, until, beat),
            None => notes[0].x,
        });
    }
    let (mut x, mut t) = (left, Fraction::ZERO);
    for it in &notes[..n] {
        let Some(start) = it.slot.start else { continue };
        if beat == start {
            return Some(it.x);
        }
        if beat < start {
            return Some(interpolate(x, it.x, t, start, beat));
        }
        x = it.x;
        t = start;
    }
    let Some(length) = notes[n - 1].slot.length else {
        return Some(x);
    };
    let until = t.checked_add(length).ok()?;
    Some(interpolate(x, end, t, until, beat))
}
fn interpolate(x: f64, x1: f64, t: Fraction, t1: Fraction, beat: Fraction) -> f64 {
    if t1 <= t {
        return x;
    }
    let f = (beat.as_f64() - t.as_f64()) / (t1.as_f64() - t.as_f64());
    x + (x1 - x) * f.clamp(0., 1.)
}

pub fn place_labels(
    row: &LRow,
    items: &[PlacedItem],
    band: &mut VoiceBand,
    m: &JianpuGrid,
    ink: &Ink,
    width: f64,
) {
    let nh = m.ink.note_height;
    let pad = nh * 0.25;
    let mut occupied = vec![];
    let mut bottom = band.bottom.unwrap_or(0.).max(nh * 0.75);
    // 高叠音及额外记号只让开相邻横坐标的文字，远处的指示仍靠近自己的音头。
    for it in items {
        let MusicElement::Note(n) = &it.element else {
            continue;
        };
        super::fingers::place(it, m, ink, &mut band.texts);
        let room = it
            .id
            .and_then(|id| m.overrides.room.get(&(id as u32)))
            .copied()
            .unwrap_or_default();
        let top = entry_top(&it.element, m) - room[0];
        band.top = band.top.min(top);
        occupied.push((it.x - nh * 0.65, it.x + nh * 0.65, false, top));
        let low = note_ink_bottom(n, m) + room[1];
        bottom = bottom.max(low);
        if room[1] > 0. {
            band.bottom = Some(bottom);
        }
    }
    for mut run in run::runs(&row.labels, m, ink, width) {
        let label = run.label;
        let Some(at) = target(label, items, width) else {
            continue;
        };
        let (pen, min_y, max_y) = (run.width, run.top, run.bottom);
        // 题号靠左贴作答区起点，音符的其他文字仍对准音头中心。
        let left = if label.name == "barNumber" {
            items.iter().take_while(|it| it.x < at).filter(|it| matches!(it.element, MusicElement::Barline(_)))
                .last().map_or(0., |it| it.x + pad)
        } else if label.name == "label" {
            at + pad
        } else {
            at - pen / 2.
        };
        let mut x = left.min(width - pen).max(0.);
        // 谱间文字会遇到贯穿上下声部的小节线，反复点也要留空。
        if label.name == "text" {
            let (mut lo, mut hi) = (0_f64, width - pen);
            for item in items {
                let MusicElement::Barline(bar) = &item.element else { continue };
                let Some(bounds) = super::spacing::barline_box(bar, m) else { continue };
                if item.x < at {
                    lo = item.x + bounds.right + pad;
                } else {
                    hi = item.x - bounds.left - pad - pen;
                    break;
                }
            }
            if lo <= hi {
                x = x.clamp(lo, hi);
            }
        }
        let right = x + pen;
        let mut y = if label.name == "barNumber" {
            band.top_in(x - pad, right + pad, -nh * 1.05) - pad - max_y
        } else if label.below {
            bottom + pad - min_y
        } else {
            band.top_in(x - pad, right + pad, -nh * 0.5) - pad - max_y
        };
        for &(a, b, below, prev) in &occupied {
            if label.below == below && a < right + pad && b > x - pad {
                y = if label.below {
                    y.max(prev + pad - min_y)
                } else {
                    y.min(prev - pad - max_y)
                };
            }
        }
        let extent = if label.below {
            band.bottom = Some(band.bottom.unwrap_or(bottom).max(y + max_y));
            y + max_y
        } else {
            band.top = band.top.min(y + min_y);
            band.text_top = Some(band.text_top.unwrap_or(0.).min(y + min_y));
            y + min_y
        };
        occupied.push((x, right, label.below, extent));
        for t in &mut run.texts {
            t.x += x;
            t.y = y;
            t.ink = t.ink.offset(x, y);
        }
        band.texts.extend(run.texts);
    }
}
