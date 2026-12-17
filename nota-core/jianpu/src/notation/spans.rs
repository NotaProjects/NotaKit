//! 把起止对象匹配到本行所覆盖的区间。跨行的线在行边继续。
use super::{row::Row, Reader, ZERO};
use nota_projection::view::ast::{Mark, MarkType, MusicElement};
use nota_score::{EventId, MarkKind, NoteId, Tuplet};
use std::ops::Range;

fn span(kind: MarkType, id: u32, start: usize, end: usize) -> Mark {
    Mark {
        kind,
        uid: id,
        bracket: None,
        start: start as i64,
        end: end as i64,
        level: 1.,
        caption: None,
        open_end: None,
        continuation_from_previous: None,
        continuation_to_next: None,
        source: ZERO,
        close_source: None,
        digits: None,
    }
}

impl Row {
    pub(super) fn tuplet(&mut self, t: &Tuplet, start: usize) {
        let mut mark = span(MarkType::Tuplet, t.id.0, start, self.ids.len() - 1);
        mark.bracket = t.bracket;
        mark.caption = Some(t.actual.to_string());
        self.line.marks.push(mark);
    }
    pub(super) fn first(&self, id: EventId) -> Option<usize> {
        self.ids.iter().position(|&a| a == Some(id.0.into()))
    }

    pub(super) fn range_mark(&mut self, r: &Reader, range: Range<usize>, id: u32, kind: &MarkKind) {
        let digit = |note: &NoteId| {
            let e = r.index.notes[note].0;
            let pos = nota_notation::stacked(r.index.events[&e].event)
                .iter()
                .position(|n| n.id == *note);
            (e, pos.unwrap_or(0) as u32)
        };
        let (a, b, ty, digits) = match kind {
            MarkKind::Tie { from, to } => {
                let (a, d0) = digit(from);
                let (b, d1) = digit(to);
                (a, b, MarkType::Slur, Some([d0, d1]))
            }
            MarkKind::Range {
                start, end, name, ..
            } => {
                let ty = match name.as_str() {
                    "slur" | "phrase" => MarkType::Slur,
                    "cresc" => MarkType::Crescendo,
                    "dim" => MarkType::Decrescendo,
                    _ => return,
                };
                (*start, *end, ty, None)
            }
            _ => return,
        };
        let from = &r.index.events[&a];
        let to = &r.index.events[&b];
        if from.voice != self.lane.voice
            || r.notation.staves[&a] != self.lane.staff
            || from.measure >= range.end
            || to.measure < range.start
        {
            return;
        }
        let first = self.first(from.grace.unwrap_or(a)).unwrap_or(0);
        let last = self
            .first(to.grace.unwrap_or(b))
            .unwrap_or(self.ids.len().saturating_sub(1));
        let mut mark = span(ty, id, first, last);
        mark.digits = digits;
        mark.continuation_from_previous = Some(from.measure < range.start);
        mark.continuation_to_next = Some(to.measure >= range.end);
        self.line.marks.push(mark);
    }

    pub(super) fn ending(&mut self, r: &Reader, range: Range<usize>, id: u32, kind: &MarkKind) {
        let MarkKind::Ending { start, end, passes } = kind else {
            return;
        };
        let boundary = |id| r.music.boundaries.iter().position(|b| b.id == id);
        let (Some(a), Some(b)) = (boundary(*start), boundary(*end)) else {
            return;
        };
        if a >= range.end || b <= range.start || self.line.voice != 1. {
            return;
        }
        let inside = |i: usize| {
            (a..b).contains(&self.slots[i].measure)
                && !matches!(&self.line.elements[i], MusicElement::Barline(_))
        };
        let Some(first) = (0..self.slots.len()).find(|&i| inside(i)) else {
            return;
        };
        let last = (first..self.slots.len())
            .rfind(|&i| inside(i))
            .unwrap_or(first);
        let mut mark = span(MarkType::Volta, id, first, last);
        mark.caption = Some(format!(
            "{}.",
            passes
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(",")
        ));
        mark.continuation_from_previous = Some(a < range.start);
        mark.continuation_to_next = Some(b > range.end);
        self.line.marks.push(mark);
    }
}
