mod extend;

use crate::locate::{event_mut, events, Slot, Target};
use crate::session::Transaction;
use nota_score::*;
use std::collections::BTreeSet;

impl Transaction {
    pub(crate) fn retime(&mut self, id: EventId, duration: Duration) -> Result<()> {
        let new = duration.value()?;
        let music = self.state.score.music_mut()?;
        let mut slot = Slot::find(music, Target::Event(id))?;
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
        let old = before.value()?;
        if new > old
            && slot.parents.is_empty()
            && matches!(&seq[i], Node::Event(e) if matches!(e.kind, EventKind::Chord(_) | EventKind::Rhythm | EventKind::Rest))
        {
            let times = timing(&self.state.score)?;
            let at = times.events.get(&id).ok_or("找不到目标音符的拍位")?;
            if let (Some(start), Some(capacity)) = (at.start, times.capacity(at.measure)) {
                if start < capacity {
                    let room = capacity.checked_sub(start)?;
                    if old <= room {
                        let music = self.state.score.music_mut()?;
                        let Node::Event(mut event) = slot.sequence(music).remove(i) else {
                            unreachable!()
                        };
                        event.duration = Some(duration);
                        self.write_span(slot, event, old, room, capacity, &times)?;
                        return Ok(());
                    }
                }
            }
        }
        let music = self.state.score.music_mut()?;
        set_duration(&mut slot.sequence(music)[i], duration);
        slot.index += 1;
        if old > new {
            self.fill_gap(&slot, old.checked_sub(new)?)?;
        } else {
            let protected = marked_events(&music.marks);
            self.make_room(&slot, new.checked_sub(old)?, &protected, false)?;
        }
        Ok(())
    }

    // 从指定位置起覆盖一段时间。整音移除交给事务修复引用，被覆盖的末音余下的拍位改写为休止。
    fn make_room(
        &mut self,
        slot: &Slot,
        mut span: Fraction,
        protected: &BTreeSet<EventId>,
        strict: bool,
    ) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let seq = slot.sequence(music);
        let i = slot.index;
        let mut end = i;
        while span > Fraction::ZERO {
            let Some(node) = seq.get(end) else { break };
            // 双音震音两端共用一个书写时值，不能拆开相邻的连音组。
            let Some(e) = events(node).first().filter(|e| match e.kind {
                EventKind::Chord(_) | EventKind::Rhythm => true,
                EventKind::Rest => plain_rest(e, protected),
                _ => false,
            }) else {
                if strict {
                    return Err(format!(
                        "第 {} 小节有不能覆盖的内容，请先调整该小节",
                        slot.measure + 1
                    ));
                }
                break;
            };
            let length = e.duration.ok_or("事件缺少时值")?.value()?;
            if span < length {
                let left = length.checked_sub(span)?;
                // 音头已经被覆盖，不能让原音在剩余拍位重新起音。
                seq.drain(i..=end);
                return self.fill_gap(slot, left);
            }
            span = span.checked_sub(length)?;
            end += 1;
        }
        seq.drain(i..end);
        Ok(())
    }

    fn fill_gap(&mut self, slot: &Slot, amount: Fraction) -> Result<()> {
        let (fill, remainder) = split_span(amount)?;
        if remainder != Fraction::ZERO {
            self.warnings
                .push(format!("余量 {remainder} 无法写成标准休止符，已保留缺拍"));
        }
        let seq = slot.sequence(self.state.score.music_mut()?);
        let replacements = fill
            .into_iter()
            .map(|value| Node::Event(Event::new(self.ids.alloc(), EventKind::Rest, Some(value))));
        seq.splice(slot.index..slot.index, replacements);
        Ok(())
    }
}

fn plain_rest(e: &Event, protected: &BTreeSet<EventId>) -> bool {
    !e.hidden
        && e.staff.is_none()
        && e.before.is_empty()
        && e.after.is_empty()
        && !protected.contains(&e.id)
}

fn set_duration(node: &mut Node, duration: Duration) {
    match node {
        Node::Event(e) => e.duration = Some(duration),
        Node::Tremolo(t) => {
            for e in &mut t.events {
                e.duration = Some(duration);
            }
        }
        Node::Tuplet(_) => unreachable!(),
    }
}

// 变拍后的空小节可能长于两个全音符。
fn split_span(mut amount: Fraction) -> Result<(Vec<Duration>, Fraction)> {
    let mut parts = Vec::new();
    while amount > Fraction::new(2, 1)? {
        parts.push(Duration { unit: 1, dots: 0 });
        amount = amount.checked_sub(Fraction::ONE)?;
    }
    let (tail, remainder) = super::rests::split(amount)?;
    parts.extend(tail);
    Ok((parts, remainder))
}

/// 按实际时长写音，单个音符无法精确表示时拆分并连接。
pub(crate) fn fit_duration(
    music: &mut Music,
    slot: &Slot,
    amount: Fraction,
    ids: &mut Ids,
) -> Result<()> {
    let seq = slot.sequence(music);
    let i = slot.index;
    let (parts, remainder) = split_span(amount)?;
    if remainder != Fraction::ZERO {
        return Err("目标时值无法用现有音符精确表示".into());
    }
    let (&first, rest) = parts.split_first().ok_or("音符剩余时值为空")?;
    set_duration(&mut seq[i], first);
    if rest.is_empty() {
        return Ok(());
    }
    let Node::Event(start) = &mut seq[i] else {
        return Err("剩余时值需要拆开双音震音，请先调整该组".into());
    };
    let after = std::mem::take(&mut start.after);
    let mut ties = Vec::new();
    let mut tail = Vec::with_capacity(rest.len());
    let mut prev = &*start;
    for &part in rest {
        let mut next = super::continuation(prev, ids, &mut ties);
        next.duration = Some(part);
        tail.push(next);
        prev = tail.last().unwrap();
    }
    let last = tail.last_mut().unwrap();
    last.after = after;
    let from = start.id;
    let to = last.id;
    let notes: std::collections::BTreeMap<_, _> = start
        .notes()
        .iter()
        .zip(last.notes())
        .map(|(a, b)| (a.id, b.id))
        .collect();
    seq.splice(i + 1..i + 1, tail.into_iter().map(Node::Event));
    for mark in &mut music.marks {
        if let MarkKind::Tie { from, .. } = &mut mark.kind {
            *from = notes.get(from).copied().unwrap_or(*from);
        }
    }
    finish_split(music, from, to, ties);
    Ok(())
}

fn finish_split(music: &mut Music, from: EventId, to: EventId, ties: Vec<Mark>) {
    for mark in &mut music.marks {
        match &mut mark.kind {
            MarkKind::Point {
                anchor: Anchor::After(id),
                ..
            }
            | MarkKind::Navigation {
                anchor: Anchor::After(id),
                ..
            } if *id == from => *id = to,
            _ => {}
        }
    }
    music.marks.extend(ties);
}

fn marked_events(marks: &[Mark]) -> BTreeSet<EventId> {
    let mut ids = BTreeSet::new();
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
