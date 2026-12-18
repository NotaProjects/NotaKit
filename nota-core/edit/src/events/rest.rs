use crate::session::Transaction;
use crate::Selection;
use nota_score::*;
use std::collections::BTreeSet;

impl Transaction {
    /// 选区内的声部分别计拍。给休止符新编号，交给 relink 清理旧音上的记号。
    pub(crate) fn replace_with_rests(&mut self, events: Vec<EventId>) -> Result<()> {
        let Some(&first) = events.first() else {
            return Ok(());
        };
        let times = timing(&self.state.score)?;
        let music = self.state.score.music_mut()?;
        let index = music.index()?;
        let start = index.event(first)?;
        let mut cursor = start.grace.unwrap_or(first);
        let target = (start.measure, start.voice);
        let selected: BTreeSet<_> = events.into_iter().collect();
        let mut affected = BTreeSet::new();
        for &id in &selected {
            let loc = index.event(id)?;
            affected.insert((loc.measure, loc.voice));
        }
        let mut whole = affected.clone();
        for loc in index.events.values() {
            if loc.grace.is_none() && !selected.contains(&loc.event.id) {
                whole.remove(&(loc.measure, loc.voice));
            }
        }
        for (m, voice) in affected {
            let measure = &music.measures[m];
            let seq = measure.voices.get(&voice).ok_or("声部未参与该小节")?;
            if matches!(seq.as_slice(), [Node::Event(e)] if e.kind == EventKind::BarRest) {
                continue;
            }
            // 未录满、弱起和自由拍保留实际时值，不能把单个短音扩成整小节。
            let full = whole.contains(&(m, voice))
                && times
                    .capacity(measure.id)
                    .is_some_and(|capacity| times.total(measure.id, voice) == Some(capacity));
            crate::bars::blocks::edit_member(music, &mut self.ids, voice, m)?;
            let seq = music.measures[m]
                .voices
                .get_mut(&voice)
                .ok_or("声部未参与该小节")?;
            if full {
                let id = self.ids.alloc();
                *seq = vec![Node::Event(Event::new(id, EventKind::BarRest, None))];
                if target == (m, voice) {
                    cursor = id;
                }
            } else {
                replace(seq, &selected, &mut self.ids, &times, &mut cursor)?;
            }
        }
        self.state.selection = Selection {
            events: vec![cursor],
            ..Default::default()
        };
        Ok(())
    }
}

fn trim_grace(e: &mut Event, selected: &BTreeSet<EventId>) {
    e.before.retain(|g| !selected.contains(&g.id));
    e.after.retain(|g| !selected.contains(&g.id));
}

fn replace(
    seq: &mut Vec<Node>,
    selected: &BTreeSet<EventId>,
    ids: &mut Ids,
    times: &Timing,
    cursor: &mut EventId,
) -> Result<()> {
    let mut output = Vec::with_capacity(seq.len());
    for node in seq.drain(..) {
        match node {
            Node::Tuplet(mut group) => {
                replace(&mut group.children, selected, ids, times, cursor)?;
                output.push(Node::Tuplet(group));
            }
            Node::Tremolo(mut group) => {
                let [a, b] = group.events.each_ref().map(|e| selected.contains(&e.id));
                if a && b {
                    let id = ids.alloc();
                    if group.events.iter().any(|e| e.id == *cursor) {
                        *cursor = id;
                    }
                    output.push(Node::Event(Event::new(
                        id,
                        EventKind::Rest,
                        group.events[0].duration,
                    )));
                } else if a || b {
                    // 双音震音各占一半书写时值，拆开后保留另一端的拍位。
                    for mut e in group.events {
                        let d = e.duration.as_mut().ok_or("震音缺少时值")?;
                        if d.unit >= 128 {
                            return Err("剩余音无法用标准时值表示，请删除整组震音".into());
                        }
                        d.unit *= 2;
                        replace_event(e, selected, ids, times, cursor, &mut output)?;
                    }
                } else {
                    for e in &mut group.events {
                        trim_grace(e, selected);
                    }
                    output.push(Node::Tremolo(group));
                }
            }
            Node::Event(e) => replace_event(e, selected, ids, times, cursor, &mut output)?,
        }
    }
    *seq = output;
    Ok(())
}

fn replace_event(
    mut e: Event,
    selected: &BTreeSet<EventId>,
    ids: &mut Ids,
    times: &Timing,
    cursor: &mut EventId,
    output: &mut Vec<Node>,
) -> Result<()> {
    if !selected.contains(&e.id) || matches!(e.kind, EventKind::Rest | EventKind::BarRest) {
        trim_grace(&mut e, selected);
        output.push(Node::Event(e));
        return Ok(());
    }
    let mut rest = |kind, duration| {
        let id = ids.alloc();
        if *cursor == e.id {
            *cursor = id;
        }
        let mut event = Event::new(id, kind, duration);
        event.staff = e.staff;
        output.push(Node::Event(event));
    };
    if e.kind == EventKind::RepeatBeat {
        let value = times
            .events
            .get(&e.id)
            .and_then(|t| t.length)
            .ok_or("重复拍的时值未定")?;
        let (parts, remainder) = crate::timing::rests::split(value)?;
        if parts.is_empty() || remainder != Fraction::ZERO {
            return Err("无法按重复拍的时值补休止".into());
        }
        for d in parts {
            rest(EventKind::Rest, Some(d));
        }
    } else if e.duration.is_none() {
        rest(EventKind::BarRest, None);
    } else {
        rest(EventKind::Rest, e.duration);
    }
    Ok(())
}
