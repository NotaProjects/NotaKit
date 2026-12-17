//! 指法沿和弦每个音头的墨迹中线排在数字右侧。多指法逐个保留命中区域。
use super::{spacing::note_right, vertical::stacked_digits};
use crate::{
    grid::JianpuGrid,
    ink::Ink,
    model::{Face, PlacedItem, PlacedText, TextKind},
};
use nota_projection::view::ast::MusicElement;
use nota_score::{EventId, NoteId};

fn marked_heads<'a>(it: &PlacedItem, m: &'a JianpuGrid) -> Option<(EventId, &'a [u32])> {
    if it.slot.continuation || m.overrides.fingers.is_empty() {
        return None;
    }
    let event = EventId(it.id? as u32);
    let ids = m.overrides.note_ids.get(&event.0)?;
    ids.iter()
        .any(|id| m.overrides.fingers.contains_key(&NoteId(*id)))
        .then_some((event, ids))
}

fn size(m: &JianpuGrid) -> f64 {
    m.style.size.note * 0.55
}

pub(super) fn width(it: &PlacedItem, m: &JianpuGrid, ink: &Ink) -> f64 {
    let Some((_, heads)) = marked_heads(it, m) else {
        return 0.;
    };
    let font = ink.chord_word.with_size(size(m));
    let gap = m.ink.note_height * 0.25;
    let mut max = 0f64;
    for id in heads {
        if let Some(fingers) = m.overrides.fingers.get(&NoteId(*id)) {
            let width = fingers
                .iter()
                .map(|(_, text)| font.char_bound(ink.env.mc, text).width() + gap)
                .sum::<f64>();
            max = max.max(width);
        }
    }
    max + gap
}

pub(super) fn place(it: &PlacedItem, m: &JianpuGrid, ink: &Ink, texts: &mut Vec<PlacedText>) {
    let Some((event, heads)) = marked_heads(it, m) else {
        return;
    };
    let MusicElement::Note(n) = &it.element else {
        return;
    };
    if n.hidden {
        return;
    }
    let font = ink.chord_word.with_size(size(m));
    let gap = m.ink.note_height * 0.25;
    let left = it.x + note_right(it, m, ink);
    let ys = std::iter::once(0.).chain(stacked_digits(n, m).into_iter().map(|d| d.y));
    for (&id, cy) in heads.iter().zip(ys) {
        let note = NoteId(id);
        let Some(fingers) = m.overrides.fingers.get(&note) else {
            continue;
        };
        let mut pen = left;
        for (mark, text) in fingers {
            let r = font.char_bound(ink.env.mc, text);
            let x = pen + gap - r.left;
            let y = cy + it.dy.unwrap_or_default() - (r.top + r.bottom) * 0.5;
            texts.push(PlacedText {
                mark_id: Some(mark.0),
                kind: TextKind::Finger(event, note),
                at: usize::MAX,
                text: text.clone(),
                face: Face::Text,
                size: font.size,
                x,
                y,
                ink: r.offset(x, y),
                xs: None,
                boxed: false,
                bold: false,
            });
            pen = x + r.right;
        }
    }
}
