use crate::{events::groups::edge, timing::rests};
use nota_score::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Splits {
    ends: BTreeMap<EventId, EventId>,
    notes: BTreeMap<NoteId, NoteId>,
    ties: Vec<Mark>,
    bar_ends: BTreeMap<MeasureId, MeasureId>,
    bar_starts: BTreeMap<MeasureId, Vec<MeasureId>>,
}

fn length(node: &Node, times: &Timing) -> Result<Fraction> {
    let at = |last| {
        edge(node, last)
            .and_then(|id| times.events.get(&id))
            .ok_or("找不到计时事件")
    };
    let a = at(false)?;
    let b = at(true)?;
    let start = a.start.ok_or("事件起点未定")?;
    let end = b
        .start
        .ok_or("事件起点未定")?
        .checked_add(b.length.ok_or("事件时值未定")?)?;
    end.checked_sub(start)
}

impl Splits {
    pub(super) fn divide(
        &mut self,
        nodes: Vec<Node>,
        capacity: Fraction,
        times: &Timing,
        ids: &mut Ids,
    ) -> Result<Vec<Vec<Node>>> {
        let mut out = vec![];
        let mut bar = vec![];
        let mut left = capacity;
        for node in nodes {
            let mut value = length(&node, times)?;
            if value <= left {
                bar.push(node);
                left = left.checked_sub(value)?;
            } else {
                let Node::Event(mut event) = node else {
                    return Err("新小节线会切开连音组或双音震音，请先调整该组".into());
                };
                let original = event.id;
                let notes: Vec<_> = event.notes().iter().map(|n| n.id).collect();
                let after = std::mem::take(&mut event.after);
                // 在每条新小节线处截断。非常规拍长可能还需要在小节内连写多个音。
                loop {
                    let chunk = left.min(value);
                    let (parts, remainder) = rests::split(chunk)?;
                    if remainder != Fraction::ZERO {
                        return Err("拆分后的时值无法用现有音符精确表示".into());
                    }
                    for d in parts {
                        event.duration = Some(d);
                        value = value.checked_sub(d.value()?)?;
                        left = left.checked_sub(d.value()?)?;
                        if value == Fraction::ZERO {
                            break;
                        }
                        let next = self.continuation(&event, ids);
                        bar.push(Node::Event(event));
                        event = next;
                    }
                    if value == Fraction::ZERO {
                        break;
                    }
                    out.push(std::mem::take(&mut bar));
                    left = capacity;
                }
                event.after = after;
                self.ends.insert(original, event.id);
                self.notes
                    .extend(notes.into_iter().zip(event.notes().iter().map(|n| n.id)));
                bar.push(Node::Event(event));
            }
            if left == Fraction::ZERO {
                out.push(std::mem::take(&mut bar));
                left = capacity;
            }
        }
        if !bar.is_empty() {
            out.push(bar);
        }
        Ok(out)
    }

    fn continuation(&mut self, e: &Event, ids: &mut Ids) -> Event {
        let mut next = Event::new(ids.alloc(), e.kind.clone(), None);
        next.staff = e.staff;
        next.hidden = e.hidden;
        if let EventKind::Chord(notes) = &mut next.kind {
            for note in notes {
                let from = note.id;
                note.id = ids.alloc();
                note.accidental = Accidental::Auto;
                self.ties.push(Mark {
                    id: ids.alloc(),
                    kind: MarkKind::Tie { from, to: note.id },
                });
            }
        }
        next
    }

    pub(super) fn measures(&mut self, old: &[Measure], new: &[Measure]) {
        self.bar_ends
            .insert(old.last().unwrap().id, new.last().unwrap().id);
        self.bar_starts
            .insert(old[0].id, new.iter().map(|m| m.id).collect());
    }

    fn anchor(&self, anchor: &mut Anchor, capacity: Fraction) -> Result<()> {
        match anchor {
            Anchor::After(id) => *id = self.ends.get(id).copied().unwrap_or(*id),
            Anchor::End(id) => *id = self.bar_ends.get(id).copied().unwrap_or(*id),
            Anchor::Fixed(id, beat) => {
                if let Some(bars) = self.bar_starts.get(id) {
                    for &bar in &bars[1..] {
                        if *beat < capacity {
                            break;
                        }
                        *beat = beat.checked_sub(capacity)?;
                        *id = bar;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn relink(
        self,
        m: &mut Music,
        capacity: Fraction,
        warnings: &mut Vec<String>,
    ) -> Result<()> {
        let marks = std::mem::take(&mut m.marks);
        let index = m.index()?;
        let mut kept = Vec::with_capacity(marks.len() + self.ties.len());
        for mut mark in marks {
            match &mut mark.kind {
                MarkKind::Point { anchor, .. } | MarkKind::Navigation { anchor, .. } => {
                    self.anchor(anchor, capacity)?
                }
                MarkKind::Tie { from, .. } => {
                    *from = self.notes.get(from).copied().unwrap_or(*from)
                }
                MarkKind::Range {
                    name, start, end, ..
                } if name == "beam" => {
                    if index.event(*start)?.measure != index.event(*end)?.measure {
                        warnings.push("原手动连杠跨过新小节线，已按拍组自动连杠".into());
                        continue;
                    }
                }
                MarkKind::Range { end, .. } | MarkKind::Lyric { end: Some(end), .. } => {
                    *end = self.ends.get(end).copied().unwrap_or(*end)
                }
                _ => {}
            }
            kept.push(mark);
        }
        kept.extend(self.ties);
        m.marks = kept;
        Ok(())
    }
}
