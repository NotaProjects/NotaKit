//! 以小节、精确拍位、同位次序建立各行共享的列，未知拍位只跟随原次序。
use super::{barline_box, meter_advance, Column, SpacedLine, MULTI_REST_WIDTH};
use crate::{
    grid::{jianpu_grace_metrics, jianpu_grace_notes, JianpuGrid},
    ink::Ink,
    model::PlacedItem,
    util::max,
};
use nota_projection::view::ast::{MusicElement, Sound};
use std::collections::HashMap;

use crate::place::vertical::accidental_lead_of;
use nota_scene::accidental::ACCIDENTAL_CLEARANCE;
use nota_scene::grace::grace_advance;
use nota_scene::jpslide::{jp_slide_arrow, jp_slide_of};
use nota_scene::jptremolo::{jp_tremolo_count, jp_tremolo_strokes};
use nota_score::Fraction;

struct ItemBox {
    left: f64,
    right: f64,
    lead: f64,
    want: f64,
    over: f64,
}

pub(super) fn fixed_space(it: &PlacedItem, m: &JianpuGrid) -> f64 {
    if it.slot.continuation {
        return 0.;
    }
    it.id
        .and_then(|id| m.overrides.spaces.get(&(id as u32)))
        .copied()
        .unwrap_or(it.slot.trailing)
}

pub(in crate::place) fn note_right(it: &PlacedItem, m: &JianpuGrid, ink: &Ink) -> f64 {
    item_box(it, m, ink).right
}

fn item_box(it: &PlacedItem, m: &JianpuGrid, ink: &Ink) -> ItemBox {
    let id = it.id.unwrap_or(-1) as u32;
    let gap = fixed_space(it, m)
        + if !it.slot.continuation && m.overrides.courtesy.contains(&id) {
            m.ink.note_height * 0.6
        } else {
            0.
        };
    let el = &it.element;
    if let MusicElement::Barline(b) = el {
        let meter = b
            .temporary_meter
            .as_ref()
            .map_or(0.0, |mt| meter_advance(mt, m));
        let Some(bx) = barline_box(b, m) else {
            return ItemBox {
                left: it.slot.trailing,
                right: meter,
                lead: 0.0,
                want: 0.0,
                over: 0.0,
            };
        };
        return ItemBox {
            left: bx.left + it.slot.trailing,
            right: bx.right + meter,
            lead: if b.temporary_meter.is_some() {
                0.0
            } else {
                bx.first / 5.0
            },
            want: 0.0,
            over: 0.0,
        };
    }
    let ch = match el {
        MusicElement::Sustain(_) => "-".to_string(),
        MusicElement::Note(n) if n.sound == Sound::Rhythm => "X".to_string(),
        MusicElement::Note(n) => n.pitch.to_string(),
        _ => "undefined".to_string(),
    };
    let d = ink.digit(&ch);
    let center = (d.ink.left + d.ink.right) / 2.0;
    let mut right = d.advance - center;
    let (mut lead, mut want, mut over) = (0.0, 0.0, 0.0);
    if let MusicElement::Note(n) = el {
        if n.multi_rest.is_some() {
            let half = (m.ink.note_height * MULTI_REST_WIDTH) / 2.0;
            return ItemBox {
                left: half + gap,
                right: half + (d.advance - (d.ink.right - d.ink.left)) / 2.0,
                lead: 0.0,
                want: 0.0,
                over: 0.0,
            };
        }
        if n.dots > 0 {
            right += ink.digit("·").advance * n.dots as f64;
        }
        let names: Vec<&str> = n.ornaments.iter().map(|o| o.name.as_str()).collect();
        let trem = jp_tremolo_count(&names);
        if trem > 0 && !n.hidden {
            right += jp_tremolo_strokes(trem, m.ink.note_height).1;
        }
        if let Some(up) = jp_slide_of(&names) {
            if !n.hidden {
                let ink_end = d.ink.right - center
                    + if n.dots > 0 {
                        ink.digit("·").advance * n.dots as f64
                    } else {
                        0.0
                    };
                right = max(right, ink_end + jp_slide_arrow(up, m.ink.note_height).width);
            }
        }
        let gm = jianpu_grace_metrics(m);
        if !n.grace_before.is_empty() {
            lead = grace_advance(&jianpu_grace_notes(&n.grace_before), &gm);
        }
        if !n.grace_after.is_empty() {
            right += grace_advance(&jianpu_grace_notes(&n.grace_after), &gm);
        }
        let lead0 = accidental_lead_of(n, m);
        if lead0 > 0.0 && m.style.look.accidental_style != "classic" {
            let h = m.ink.note_height;
            over = max(0.0, lead0 - d.ink.left);
            want = over + h * ACCIDENTAL_CLEARANCE;
        }
    }
    ItemBox {
        left: center + gap,
        right,
        lead,
        want,
        over,
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Hash, Copy, Clone)]
enum Beat {
    Exact(Fraction),
    Unresolved(usize),
    End,
}
struct ColKey {
    bar: usize,
    beat: Beat,
    occ: usize,
    col: Column,
}

pub(super) fn columns_of(lines: &[SpacedLine], m: &JianpuGrid, ink: &Ink) -> Vec<Column> {
    let mut keys: HashMap<(usize, Beat, usize), usize> = HashMap::new();
    let mut entries: Vec<ColKey> = vec![];
    for (v, l) in lines.iter().enumerate() {
        let mut bar = l.bar_base.unwrap_or(0.0) as usize;
        let mut seen: HashMap<(usize, Beat), usize> = HashMap::new();
        for (i, it) in l.items.iter().enumerate() {
            let is_bar = matches!(it.element, MusicElement::Barline(_));
            let beat = if is_bar {
                Beat::End
            } else {
                it.slot
                    .start
                    .map(Beat::Exact)
                    .unwrap_or(Beat::Unresolved(i))
            };
            let base = (bar, beat);
            let occ = *seen.get(&base).unwrap_or(&0);
            seen.insert(base, occ + 1);
            let key = (base.0, base.1, occ);
            let e = *keys.entry(key).or_insert_with(|| {
                entries.push(ColKey {
                    bar,
                    beat,
                    occ,
                    col: Column {
                        members: vec![],
                        bar: is_bar,
                        rhythm: 0.,
                        fixed: 0.,
                        left: 0.0,
                        right: 0.0,
                        lead: 0.0,
                        want: 0.0,
                        over: 0.0,
                        pad: 0.0,
                    },
                });
                entries.len() - 1
            });
            let mut b = item_box(it, m, ink);
            if l.scale != 1.0 {
                let k = l.scale;
                b = ItemBox {
                    left: b.left * k,
                    right: b.right * k,
                    lead: b.lead * k,
                    want: b.want * k,
                    over: b.over * k,
                };
            }
            let c = &mut entries[e].col;
            c.members.push((v, i));
            if !is_bar {
                let slot = nota_projection::rhythm::slot_width(it.beats);
                if c.rhythm == 0. || slot < c.rhythm {
                    c.rhythm = slot;
                }
                c.fixed = c.fixed.max(fixed_space(it, m));
            }
            c.left = max(c.left, b.left);
            c.right = max(c.right, b.right);
            c.lead = max(c.lead, b.lead);
            c.want = max(c.want, b.want);
            c.over = max(c.over, b.over);
            let fingers = crate::place::fingers::width(it, m, ink);
            c.pad = max(c.pad, (l.pad.get(i).copied().unwrap_or(0.0) + fingers) * l.scale);
            if is_bar {
                bar += 1;
            }
        }
    }
    entries.sort_by_key(|e| (e.bar, e.beat, e.occ));
    let mut cols: Vec<_> = entries.into_iter().map(|e| e.col).collect();
    // 简谱锚点在数字中心。小节两端各留半格，其余留白按时值分配到各格。
    for bar in cols.split_mut(|c| c.bar) {
        let span: f64 = bar.iter().map(|c| c.rhythm).sum();
        if span > 0. {
            let scale = nota_projection::rhythm::measure_width(span) * super::TENTH / span;
            for c in bar {
                c.rhythm *= scale;
            }
        }
    }
    cols
}
