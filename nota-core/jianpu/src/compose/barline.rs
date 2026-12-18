//! 小节线（含反复点、跳转记号）的绘制。

use nota_projection::view::ast::{BarlineType, MusicElement};
use nota_scene::barline::{BarlineGlyph, BarlineStyle};
use nota_scene::scene::{Edge, Identity, IdentityKind, Node};

use super::ctx::{font, ident, items_key, Ctx, ItemsKey};
use super::header::paint_meter;
use super::note::paint_ornaments;
use crate::barspec::fanqie_barline_spec;
use crate::grid::barline_span;
use crate::model::PlacedItem;
use crate::place::spacing::TIME_SIG_PAD_EM;

/// 一条小节线。线本身收在一个组里，返回它在 `root.k` 里的下标（线不画时为 None）。
/// `key` / `at`：这条线在哪串 items 的第几个（查上方带用）。`span_height` > 0 时贯穿到 baseline + span_height
#[allow(clippy::too_many_arguments)]
pub fn paint_barline(
    c: &Ctx,
    root: &mut Node,
    x: f64,
    baseline: f64,
    it: &PlacedItem,
    key: ItemsKey,
    at: usize,
    span_height: f64,
    extra_top: f64,
) -> Option<usize> {
    let m = c.m;
    let MusicElement::Barline(el) = &it.element else {
        return None;
    };
    let meter_font = || {
        if let Some(face) = &m.style.font.key_meter {
            return face.at(m.style.size.key_meter * 0.85);
        }
        font(
            &m.style.font.text.family,
            m.style.size.key_meter * 0.85,
            false,
        )
    };
    if matches!(el.kind, BarlineType::Hidden | BarlineType::Invisible) || it.no_barline {
        if !el.ornaments.is_empty() {
            let mut g = Node::group();
            paint_ornaments(c, &mut g, &el.ornaments, key, at, x, baseline);
            root.push(g);
        }
        if let Some(tm) = &el.temporary_meter {
            paint_meter(
                c,
                root,
                x + m.style.size.note * TIME_SIG_PAD_EM,
                baseline,
                tm.numerator,
                tm.denominator,
                &meter_font(),
                tm.label.as_deref(),
            );
            if let Some(node) = root.k.last_mut() {
                let change = it.slot.measure + usize::from(at > 0);
                node.add_class(&format!("nk-time-{change}"));
            }
        }
        return None;
    }
    let (top, bottom) = barline_span(m);
    let Some((spec, final_)) = fanqie_barline_spec(el) else {
        if !el.ornaments.is_empty() {
            let mut og = Node::group();
            paint_ornaments(c, &mut og, &el.ornaments, key, at, x, baseline);
            root.push(og);
        }
        return None;
    };
    let r = BarlineGlyph::new(
        &spec,
        final_,
        &BarlineStyle {
            top: top - extra_top,
            bot: bottom + span_height,
            light: m.style.stroke.barline,
            heavy: m.style.stroke.final_barline,
            gap: None,
            dot_radius: Some(m.style.dot.repeat),
            dots: None,
            color: c.ink,
        },
    );
    let ox = x - r.width / 2.0;
    if let Some(tm) = &el.temporary_meter {
        let right = if spec.repeat_forward {
            r.width + 2.0 * m.style.dot.repeat
        } else {
            r.lines.last().map_or(f64::NAN, |&i| {
                let n = &r.items[i];
                n.x() + n.line_ref().map_or(0.0, |l| l.stroke_width)
            })
        };
        paint_meter(
            c,
            root,
            ox + right + m.style.size.note * TIME_SIG_PAD_EM,
            baseline,
            tm.numerator,
            tm.denominator,
            &meter_font(),
            tm.label.as_deref(),
        );
        if let Some(node) = root.k.last_mut() {
            let change = it.slot.measure + usize::from(at > 0);
            node.add_class(&format!("nk-time-{change}"));
        }
    }
    if !el.ornaments.is_empty() {
        let mut og = Node::group();
        paint_ornaments(c, &mut og, &el.ornaments, key, at, x, baseline);
        root.push(og);
    }
    let mut g = Node::group();
    for mut item in r.items {
        item.shift(ox, baseline);
        g.push(item);
    }
    g.id = Some(Identity {
        measure: Some(it.slot.measure as u32),
        edge: Some(if at == 0 { Edge::Before } else { Edge::After }),
        ..ident(IdentityKind::Barline)
    });
    root.push(g);
    Some(root.k.len() - 1)
}

/// 整行统一决定上沿。旋律中的零星和弦只影响避让，不拉长相邻小节线。
pub(super) fn paint_row(c: &Ctx, root: &mut Node, items: &[PlacedItem], y: f64, span: impl Fn(usize) -> f64) {
    use crate::place::vertical::digits_top;
    use nota_projection::view::ast::Sound;
    let (mut chords, mut pitched) = (0, 0);
    let mut top = 0f64;
    for it in items {
        let MusicElement::Note(n) = &it.element else {
            continue;
        };
        if n.hidden || n.sound != Sound::Note {
            continue;
        }
        pitched += 1;
        if n.stack.is_some() {
            chords += 1;
            top = top.min(digits_top(n, c.m));
        }
    }
    let extra = if nota_notation::dense_chords(chords, pitched) {
        (barline_span(c.m).0 - top + c.m.ink.note_height * 0.15).max(0.)
    } else {
        0.
    };
    for (at, it) in items.iter().enumerate() {
        if matches!(it.element, MusicElement::Barline(_)) && it.dy.is_none() {
            paint_barline(
                c,
                root,
                c.m.page.margin.left + it.x,
                y,
                it,
                items_key(items),
                at,
                span(it.slot.measure),
                extra,
            );
        }
    }
}
