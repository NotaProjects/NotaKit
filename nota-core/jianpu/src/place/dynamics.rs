//! 力度和渐强弱线共用谱行下方的空间，先缩短线端让出力度字形，排不下才换层。
use super::{labels::target, marks::below_arcs_bottom, vertical::line_ink_bottom};
use crate::{
    grid::JianpuGrid,
    ink::Ink,
    model::{Face, PlacedItem, PlacedMark, PlacedText, TextKind},
    view::LRow,
};
use nota_notation::symbols;
use nota_projection::view::ast::MarkType;
use nota_scene::{
    dynamics::DYNAMIC_SIZE,
    hairpin::{jp_hairpin, jp_hairpin_line_width},
};

pub(super) fn collect(
    row: &LRow,
    items: &[PlacedItem],
    m: &JianpuGrid,
    ink: &Ink,
    width: f64,
) -> Vec<PlacedText> {
    let size = m.style.size.note * DYNAMIC_SIZE;
    row.labels
        .iter()
        .filter_map(|label| {
            let text = char::from_u32(symbols::dynamic(&label.name)?)?.to_string();
            let at = target(label, items, width)?;
            let r = ink.smufl(&text, size);
            let left = (at - r.width() / 2.).min(width - r.width()).max(0.);
            let x = left - r.left;
            Some(PlacedText {
                mark_id: Some(label.id),
                kind: TextKind::Direction,
                at: usize::MAX,
                text,
                face: Face::Music,
                size,
                x,
                y: 0.,
                ink: r.offset(x, 0.),
                xs: None,
                boxed: false,
                bold: false,
            })
        })
        .collect()
}

struct Level {
    spans: Vec<(f64, f64)>,
    height: f64,
    mid: f64,
}

fn reserve(levels: &mut Vec<Level>, left: f64, right: f64, gap: f64, height: f64) -> usize {
    let free = |layer: &Level| {
        layer
            .spans
            .iter()
            .all(|&(a, b)| right + gap <= a || b + gap <= left)
    };
    let k = levels.iter().position(free).unwrap_or(levels.len());
    if k == levels.len() {
        levels.push(Level {
            spans: vec![],
            height: 0.,
            mid: 0.,
        });
    }
    levels[k].spans.push((left, right));
    levels[k].height = levels[k].height.max(height);
    k
}

pub(super) fn place(
    items: &[PlacedItem],
    marks: &mut [PlacedMark],
    dyns: &mut [PlacedText],
    m: &JianpuGrid,
    ink: &Ink,
) -> Option<f64> {
    let mut levels = vec![];
    let gap = m.style.vertical.slur_gap;
    let nh = m.ink.note_height;
    let hairpin = nh * jp_hairpin::HALF * 2. + jp_hairpin_line_width(m.style.stroke.hairpin, nh);
    let mut rows = Vec::new();
    dyns.sort_by(|a, b| a.ink.left.total_cmp(&b.ink.left));
    for t in dyns.iter() {
        rows.push(reserve(
            &mut levels,
            t.ink.left,
            t.ink.right,
            gap,
            t.ink.height(),
        ));
    }
    let mut low = line_ink_bottom(items, m).max(below_arcs_bottom(marks, m, ink));
    let mut wedges = vec![];
    for mk in marks
        .iter_mut()
        .filter(|mk| matches!(mk.mark.kind, MarkType::Crescendo | MarkType::Decrescendo))
    {
        let (mut a, mut b) = (mk.x0, mk.x1);
        for t in dyns.iter() {
            if t.ink.right <= a - gap || t.ink.left >= b + gap {
                continue;
            }
            if t.ink.left <= mk.x0 + nh {
                a = a.max(t.ink.right + gap);
            } else if t.ink.right >= mk.x1 - nh {
                b = b.min(t.ink.left - gap);
            }
        }
        if b - a >= nh.max(6.) {
            mk.x0 = a;
            mk.x1 = b;
        }
        let level = reserve(&mut levels, mk.x0, mk.x1.max(mk.x0 + 6.), gap, hairpin);
        wedges.push((mk, level));
    }
    if levels.is_empty() {
        return None;
    }
    for level in &mut levels {
        level.mid = low + gap * 1.5 + level.height * 0.5;
        low = level.mid + level.height * 0.5;
    }
    for (t, i) in dyns.iter_mut().zip(rows) {
        let dy = levels[i].mid - (t.ink.top + t.ink.bottom) / 2.;
        t.y += dy;
        t.ink = t.ink.offset(0., dy);
    }
    for (mk, i) in wedges {
        mk.y = Some(levels[i].mid + hairpin * 0.5 - mk.dy.unwrap_or_default());
    }
    Some(low)
}
