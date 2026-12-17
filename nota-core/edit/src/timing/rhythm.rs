use crate::locate::{event_mut, events, Slot, Target};
use crate::session::Transaction;
use nota_score::*;

impl Transaction {
    pub(crate) fn retime(&mut self, id: EventId, duration: Duration) -> Result<()> {
        let new = duration.value()?;
        let music = self.state.score.music_mut()?;
        let slot = Slot::find(music, Target::Event(id))?;
        let protected = marked_events(&music.marks);
        let seq = slot.sequence(music);
        let i = slot.index;
        if !events(&seq[i]).iter().any(|e| e.id == id) {
            // 倚音不参与主序列计拍。
            event_mut(music, id)?.duration = Some(duration);
            return Ok(());
        }
        let before = events(&seq[i])[0]
            .duration
            .ok_or("整小节记号或拍重复没有书写时值")?;
        if before == duration {
            return Ok(());
        }
        match &mut seq[i] {
            Node::Event(e) => {
                e.duration = Some(duration);
            }
            Node::Tremolo(t) => {
                for e in &mut t.events {
                    e.duration = Some(duration);
                }
            }
            Node::Tuplet(_) => unreachable!(),
        };

        let mut available = before.value()?;
        let mut end = i + 1;
        while available < new {
            let Some(Node::Event(e)) = seq.get(end) else {
                break;
            };
            // 只在当前小节、声部和连音层内连续消耗普通休止。
            if e.kind != EventKind::Rest
                || e.hidden
                || e.staff.is_some()
                || !e.before.is_empty()
                || !e.after.is_empty()
                || protected.contains(&e.id)
            {
                break;
            }
            available = available.checked_add(e.duration.ok_or("休止符缺少时值")?.value()?)?;
            end += 1;
        }
        let amount = available.checked_sub(available.min(new))?;
        let (fill, remainder) = super::rests::split(amount)?;
        if remainder != Fraction::ZERO {
            self.warnings
                .push(format!("余量 {remainder} 无法写成标准休止符，已保留缺拍"));
        }
        let replacements = fill.into_iter().map(|value| {
            let id = self.ids.alloc();
            Node::Event(Event::new(id, EventKind::Rest, Some(value)))
        });
        seq.splice(i + 1..end, replacements);
        Ok(())
    }
}

fn marked_events(marks: &[Mark]) -> std::collections::BTreeSet<EventId> {
    let mut ids = std::collections::BTreeSet::new();
    for mark in marks {
        match mark.kind {
            MarkKind::Point { anchor, .. } | MarkKind::Navigation { anchor, .. } => {
                if let Anchor::Before(id) | Anchor::After(id) = anchor {
                    ids.insert(id);
                }
            }
            MarkKind::Range { start, end, .. } => ids.extend([start, end]),
            MarkKind::Lyric { start, end, .. } => {
                ids.insert(start);
                ids.extend(end);
            }
            _ => {}
        }
    }
    ids
}
