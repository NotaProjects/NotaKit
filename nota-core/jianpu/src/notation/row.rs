//! 每个显示谱表上的每个活动声部有自己的行。别的声部缺席时仍保留小节位置。
use super::{events::blank, Label, Lane, Reader, ZERO};
use crate::view::{LRow, Slot};
use nota_projection::view::ast::{
    BarlineElement, BarlineType as Bar, MusicElement as El, ScoreLine,
};
use nota_score::*;
use std::ops::Range;

/// 局部叠置只改变声部间距与括号范围。占位、跨行连线和歌词需要完整的编辑行。
pub(super) fn local_measures(parent: &LRow, row: &LRow, range: Range<usize>) -> std::collections::BTreeSet<usize> {
    use std::collections::BTreeSet;
    if !parent.local.is_empty() || !parent.line.lyrics.is_empty() || !row.line.lyrics.is_empty()
        || !row.line.marks.is_empty() || !row.labels.is_empty() || range.len() < 2 {
        return BTreeSet::new();
    }
    let pitched = |r: &LRow| r.line.elements.iter().zip(&r.slots)
        .filter_map(|(el,s)| matches!(el, El::Note(n) if !n.hidden && n.sound == nota_projection::view::ast::Sound::Note)
            .then_some(s.measure)).collect::<BTreeSet<_>>();
    let active = pitched(row);
    if active.is_empty() || active.len() > 2 || active.len() * 2 > range.len()
        || !active.is_subset(&pitched(parent)) {
        return BTreeSet::new();
    }
    for ((el, slot), id) in row.line.elements.iter().zip(&row.slots).zip(&row.ids) {
        if !matches!(el, El::Barline(_)) && !matches!(el, El::Note(n) if n.hidden && n.placeholder == Some(true)) && id.is_some() && !active.contains(&slot.measure) {
            return BTreeSet::new();
        }
    }
    active
}

pub(super) struct Row {
    pub line: ScoreLine,
    pub slots: Vec<Slot>,
    pub ids: Vec<Option<i64>>,
    pub labels: Vec<Label>,
    pub lane: Lane,
}

impl Row {
    pub fn new(lane: Lane, num: usize) -> Self {
        let line = ScoreLine {
            voice: (num + 1) as f64,
            variant: None,
            caption: None,
            raw: String::new(),
            source: ZERO,
            elements: vec![],
            lyrics: vec![],
            marks: vec![],
        };
        Self {
            line,
            slots: vec![],
            ids: vec![],
            labels: vec![],
            lane,
        }
    }
    pub fn push(&mut self, el: El, id: Option<u32>, slot: Slot) {
        self.line.elements.push(el);
        self.ids.push(id.map(i64::from));
        self.slots.push(slot);
    }

    pub fn build(mut self, r: &Reader, range: Range<usize>, lanes: &[Lane]) -> Result<LRow> {
        let mut i = range.start;
        let m = r.music;
        if let Some(part) = m.parts.iter().find(|p| !p.name.is_empty() && p.staves.iter().any(|s|s.id==self.lane.staff)) {
            if lanes.iter().find(|l|part.staves.iter().any(|s|s.id==l.staff))==Some(&self.lane) {
                self.line.caption=Some(part.name.clone());
            }
        }
        // 转拍和起反复跟随下一小节。换行时所有声部保留同一列，只在首行印拍号。
        let repeat = r.show("barlines")
            && matches!(m.boundaries[i].line, Barline::Repeat { start: true, .. });
        let meter = r.show("time") && m.measures[i].meter.is_some();
        if repeat || meter {
            let kind = if repeat {
                Bar::RepeatStart
            } else {
                Bar::Invisible
            };
            self.barline(r, i, Some(i), kind);
        }
        while i < range.end {
            let bar = &m.measures[i];
            let end = i + r.notation.rests.get(&bar.id).copied().unwrap_or(1);
            let before = self.ids.len();
            if let Some(nodes) = bar.voices.get(&self.lane.voice) {
                self.sequence(r, i, nodes)?;
            }
            if self.ids.len() == before {
                let empty = r
                    .notation
                    .empty
                    .get(&(bar.id, self.lane.voice))
                    .copied()
                    .filter(|_| self.lane.home);
                let mut n = blank();
                n.placeholder = Some(empty.is_none());
                self.push(
                    El::Note(n),
                    empty,
                    Slot {
                        measure: i,
                        start: Some(Fraction::ZERO),
                        length: r.time.capacity(bar.id),
                        ..Default::default()
                    },
                );
            }
            let boundary = m.boundaries[end].line;
            let ty = if !r.show("barlines") {
                Bar::Invisible
            } else {
                match boundary {
                    Barline::Hidden => Bar::Invisible,
                    Barline::Double => Bar::Double,
                    Barline::Final => Bar::End,
                    Barline::Repeat {
                        start: true,
                        end: Some(_),
                    } if end == range.end => Bar::RepeatEnd,
                    Barline::Repeat {
                        start: true,
                        end: None,
                    } if end == range.end => Bar::Normal,
                    Barline::Repeat {
                        start: true,
                        end: Some(_),
                    } => Bar::RepeatBoth,
                    Barline::Repeat {
                        start: true,
                        end: None,
                    } => Bar::RepeatStart,
                    Barline::Repeat { start: false, .. } => Bar::RepeatEnd,
                    _ => Bar::Normal,
                }
            };
            self.barline(r, end - 1, (end < range.end).then_some(end), ty);
            i = end;
        }
        self.marks(r, range, lanes)?;
        Ok(LRow::new(
            self.line,
            self.slots,
            self.ids,
            self.labels,
            self.lane.group,
            self.lane.brace,
        ))
    }

    fn barline(&mut self, r: &Reader, i: usize, next: Option<usize>, kind: Bar) {
        let change = next
            .filter(|_| r.show("time") && self.line.voice == 1.)
            .and_then(|j| r.music.measures[j].meter.as_ref())
            .and_then(super::meter);
        let bar = BarlineElement {
            kind,
            temporary_meter: change,
            temporary_key: None,
            ornaments: vec![],
            annotation: None,
            repeat_forward_after: None,
            code: String::new(),
            source: ZERO,
        };
        self.push(
            El::Barline(bar),
            None,
            Slot {
                measure: i,
                ..Slot::default()
            },
        );
    }
}
