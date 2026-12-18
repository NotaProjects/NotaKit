use super::{finish_split, plain_rest};
use crate::locate::Slot;
use crate::session::Transaction;
use crate::timing::{continuation, rests};
use nota_score::*;
use std::collections::BTreeSet;

impl Transaction {
    /// 只拆开正在延长的事件，后续小节各自从第一拍覆盖，不重排整段音乐。
    pub(super) fn extend_across(
        &mut self,
        mut slot: Slot,
        mut remaining: Fraction,
        mut room: Fraction,
        mut capacity: Fraction,
        protected: &BTreeSet<EventId>,
    ) -> Result<()> {
        let seq = slot.sequence(self.state.score.music_mut()?);
        let Node::Event(mut event) = seq.remove(slot.index) else {
            unreachable!()
        };
        let original = event.id;
        let after = std::mem::take(&mut event.after);
        let mut ties = Vec::new();
        let mut occupied = event.duration.unwrap().value()?;
        let mut empty = false;
        loop {
            let chunk = remaining.min(room);
            self.make_room(&slot, chunk.checked_sub(occupied)?, protected, true)?;
            if empty && chunk < room {
                self.fill_gap(&slot, room.checked_sub(chunk)?)?;
            }
            let (parts, remainder) = rests::split(chunk)?;
            if remainder != Fraction::ZERO {
                return Err("跨小节的时值无法用现有音符精确表示".into());
            }
            let music = self.state.score.music_mut()?;
            let seq = slot.sequence(music);
            if remaining > room && slot.index < seq.len() {
                return Err(format!(
                    "第 {} 小节已经超拍，请先调整该小节",
                    slot.measure + 1
                ));
            }
            for part in parts {
                event.duration = Some(part);
                remaining = remaining.checked_sub(part.value()?)?;
                if remaining == Fraction::ZERO {
                    let last = event.id;
                    event.after = after;
                    seq.insert(slot.index, Node::Event(event));
                    finish_split(music, original, last, ties);
                    return Ok(());
                }
                let next = continuation(&event, &mut self.ids, &mut ties);
                seq.insert(slot.index, Node::Event(event));
                slot.index += 1;
                event = next;
            }

            slot.measure += 1;
            slot.index = 0;
            occupied = Fraction::ZERO;
            if slot.measure == music.measures.len() {
                // 复用续录的终止线处理，选区仍留在被修改的首音。
                let selection = self.state.selection.clone();
                self.insert_measure(None, Some(slot.voice), true, true)?;
                self.state.selection = selection;
            }
            let music = self.state.score.music_mut()?;
            let bar = &mut music.measures[slot.measure];
            if let Some(meter) = &bar.meter {
                capacity = meter.capacity()?.unwrap_or(remaining);
            }
            room = capacity;
            let seq = bar.voices.entry(slot.voice).or_default();
            if matches!(seq.as_slice(), [Node::Event(e)] if e.kind == EventKind::BarRest && plain_rest(e, protected))
            {
                crate::bars::blocks::edit_member(music, &mut self.ids, slot.voice, slot.measure)?;
                slot.sequence(music).clear();
                empty = true;
            } else {
                empty = seq.is_empty();
            }
        }
    }
}
