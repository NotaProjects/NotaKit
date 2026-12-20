use super::{finish_split, marked_events, plain_rest};
use crate::locate::{events, Slot};
use crate::session::Transaction;
use crate::timing::{continuation, rests};
use crate::Selection;
use nota_score::*;

impl Transaction {
    pub(crate) fn enter_at(&mut self, slot: Slot, event: Event) -> Result<()> {
        let times = timing(&self.state.score)?;
        let music = self.state.score.music_mut()?;
        let measure = music.measures[slot.measure].id;
        let voice = slot.voice;
        let seq = slot.sequence(music);
        let (last, measure) = if let Some(capacity) = times.capacity(measure) {
            let start = match seq.get(slot.index) {
                Some(node) => events(node)
                    .first()
                    .and_then(|e| times.events.get(&e.id)?.start),
                None => times.total(measure, voice),
            }
            .ok_or("此处拍位未定，请先检查计时组和时值")?;
            if start > capacity {
                return Err("该小节已超拍，请先调整时值".into());
            }
            self.write_span(
                slot,
                event,
                Fraction::ZERO,
                capacity.checked_sub(start)?,
                capacity,
                &times,
            )?
        } else {
            if slot.index == 0
                && matches!(seq.as_slice(), [Node::Event(e)] if e.kind == EventKind::BlankBar)
            {
                seq.clear();
            }
            let id = event.id;
            seq.insert(slot.index, Node::Event(event));
            (id, measure)
        };
        self.state.selection = Selection {
            events: vec![last],
            measure: Some(measure),
            voice: Some(voice),
            ..Default::default()
        };
        Ok(())
    }

    // 录入和改长时值共用覆盖规则。occupied 是原音已占的时长，新录入时为零。
    pub(super) fn write_span(
        &mut self,
        mut slot: Slot,
        mut event: Event,
        mut occupied: Fraction,
        mut room: Fraction,
        mut capacity: Fraction,
        times: &Timing,
    ) -> Result<(EventId, MeasureId)> {
        let protected = marked_events(&self.state.score.music()?.marks);
        let original = event.id;
        let after = std::mem::take(&mut event.after);
        let mut ties = Vec::new();
        let duration = event.duration.ok_or("录入需要时值")?;
        let length = duration.value()?;
        let mut remaining = length;
        // 直接从满小节尾部续写时，新小节仍允许逐音录入。只有长音的续段需要补足余拍。
        let first = slot.measure + usize::from(room == Fraction::ZERO);
        loop {
            let music = self.state.score.music_mut()?;
            let bar = &mut music.measures[slot.measure];
            let measure = bar.id;
            let seq = bar.voices.entry(slot.voice).or_default();
            let whole = slot.index == 0
                && matches!(seq.as_slice(), [Node::Event(e)]
                if matches!(e.kind, EventKind::BarRest | EventKind::BlankBar) && plain_rest(e, &protected));
            let fill = whole || (first != slot.measure && seq.is_empty());
            if whole {
                crate::bars::blocks::edit_member(music, &mut self.ids, slot.voice, slot.measure)?;
                slot.sequence(music).clear();
            }
            self.complete_other_voices(&slot, times, capacity)?;
            if room > Fraction::ZERO {
                let chunk = remaining.min(room);
                self.make_room(&slot, chunk.checked_sub(occupied)?, &protected, true)?;
                if fill && chunk < room {
                    self.fill_gap(&slot, room.checked_sub(chunk)?)?;
                }
                let music = self.state.score.music_mut()?;
                let seq = slot.sequence(music);
                if remaining > room && slot.index < seq.len() {
                    return Err(format!(
                        "第 {} 小节已经超拍，请先调整该小节",
                        slot.measure + 1
                    ));
                }
                let (parts, remainder) = if chunk == length {
                    (vec![duration], Fraction::ZERO)
                } else {
                    rests::split(chunk)?
                };
                if remainder != Fraction::ZERO {
                    return Err("跨小节的时值无法用现有音符精确表示".into());
                }
                for part in parts {
                    event.duration = Some(part);
                    remaining = remaining.checked_sub(part.value()?)?;
                    if remaining == Fraction::ZERO {
                        let last = event.id;
                        event.after = after;
                        seq.insert(slot.index, Node::Event(event));
                        finish_split(music, original, last, ties);
                        return Ok((last, measure));
                    }
                    let next = continuation(&event, &mut self.ids, &mut ties);
                    seq.insert(slot.index, Node::Event(event));
                    slot.index += 1;
                    event = next;
                }
            }
            slot.measure += 1;
            slot.index = 0;
            occupied = Fraction::ZERO;
            if slot.measure == self.state.score.music()?.measures.len() {
                let selection = self.state.selection.clone();
                self.continue_measure(slot.voice)?;
                self.state.selection = selection;
            }
            let bar = &self.state.score.music()?.measures[slot.measure];
            if let Some(meter) = &bar.meter {
                capacity = meter.capacity()?.unwrap_or(remaining);
            }
            room = capacity;
        }
    }

    // 仅补此次写入触及的小节。原谱明确缺席的声部不参与。
    fn complete_other_voices(
        &mut self,
        slot: &Slot,
        times: &Timing,
        capacity: Fraction,
    ) -> Result<()> {
        let bar = &self.state.score.music()?.measures[slot.measure];
        let measure = bar.id;
        let mut gaps = vec![];
        for (&voice, seq) in &bar.voices {
            if voice == slot.voice {
                continue;
            }
            if let Some(total) = times.total(measure, voice).filter(|&t| t < capacity) {
                gaps.push((voice, seq.len(), capacity.checked_sub(total)?));
            }
        }
        for (voice, index, gap) in gaps {
            let other = Slot {
                voice,
                index,
                ..slot.clone()
            };
            if index == 0 {
                other
                    .sequence(self.state.score.music_mut()?)
                    .push(Node::Event(Event::new(
                        self.ids.alloc(),
                        EventKind::BarRest,
                        None,
                    )));
            } else {
                self.fill_gap(&other, gap)?;
            }
        }
        Ok(())
    }
}
