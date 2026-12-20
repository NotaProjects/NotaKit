use super::groups::edge;
use crate::locate::{measure_index, Slot, Target};
use crate::session::Transaction;
use crate::{Input, Position, Selection};
use nota_score::*;

impl Transaction {
    pub(crate) fn insert(&mut self, at: Position, input: Input) -> Result<()> {
        let event = input.event(&mut self.ids);
        self.insert_nodes(at, vec![event.id], vec![Node::Event(event)])
    }

    pub(crate) fn insert_nodes(
        &mut self,
        at: Position,
        ids: Vec<EventId>,
        nodes: Vec<Node>,
    ) -> Result<()> {
        let count = usize::from(at.before.is_some())
            + usize::from(at.after.is_some())
            + usize::from(at.group.is_some());
        if count > 1 {
            return Err("插入位置只能指定一个锚点".into());
        }
        let music = self.state.score.music()?;
        let mut adjacent = None;
        let (voice, m) = if let Some(group) = at.group {
            crate::intents::check_capacity(music, group, &nodes)?;
            let slot = Slot::find(music, Target::Group(group))?;
            (slot.voice, slot.measure)
        } else if let Some(event) = at.before.or(at.after) {
            let slot = Slot::find(music, Target::Event(event))?;
            let pos = (slot.voice, slot.measure);
            adjacent = Some((slot, event));
            pos
        } else {
            let voice = at
                .voice
                .or(self.state.selection.voice)
                .or_else(|| music.voices().next().map(|v| v.id))
                .ok_or("找不到输入声部")?;
            let m = at
                .measure
                .map(|id| measure_index(music, id))
                .transpose()?
                .unwrap_or(music.measures.len().saturating_sub(1));
            (voice, m)
        };
        if at.voice.is_some_and(|v| v != voice)
            || at.measure.is_some_and(|id| music.measures[m].id != id)
        {
            return Err("输入锚点与指定小节或声部不符".into());
        }
        if music.measures.is_empty() {
            self.insert_measure(None, Some(voice), true, true)?;
        }
        let music = self.state.score.music_mut()?;
        let mut measure = music.measures[m].id;
        if let Some(group) = at.group {
            let slot = Slot::find(music, Target::Group(group))?;
            let Node::Tuplet(t) = &mut slot.sequence(music)[slot.index] else {
                return Err("找不到连音组".into());
            };
            t.children.extend(nodes);
        } else {
            let mut target = None;
            if let Some((mut slot, anchor)) = adjacent {
                let after = at.after.is_some();
                // 组的外边界属于父序列。位于震音两端之间则不允许插入。
                loop {
                    let seq = slot.sequence(music);
                    if edge(&seq[slot.index], after) != Some(anchor) {
                        return Err("请在主音或整组震音前后录入".into());
                    }
                    let pos = slot.index + usize::from(after);
                    if (pos == 0 || pos == seq.len()) && !slot.parents.is_empty() {
                        slot.index = slot.parents.pop().unwrap();
                    } else {
                        if !(slot.parents.is_empty() && pos == seq.len()) {
                            target = Some((slot, pos));
                        }
                        break;
                    }
                }
            }
            if at.overwrite
                && target
                    .as_ref()
                    .is_none_or(|(slot, _)| slot.parents.is_empty())
            {
                let seq = music.measures[m].voices.entry(voice).or_default();
                let index = target.map_or(seq.len(), |(_, pos)| pos);
                let Ok([Node::Event(event)]) = <[Node; 1]>::try_from(nodes) else {
                    return Err("按拍位录入需要一个音符或休止符".into());
                };
                return self.enter_at(
                    Slot {
                        measure: m,
                        voice,
                        parents: vec![],
                        index,
                    },
                    event,
                );
            }
            if let Some((slot, pos)) = target {
                slot.sequence(music).splice(pos..pos, nodes);
            } else {
                let Some(index) = self.append_position(m, voice, at.stay)? else {
                    return Ok(());
                };
                let music = self.state.score.music_mut()?;
                let seq = music.measures[index].voices.entry(voice).or_default();
                seq.extend(nodes);
                measure = music.measures[index].id;
            }
        }
        let group = if let Some(g) = at.group {
            let t = timing(&self.state.score)?;
            t.tuplets
                .get(&g)
                .filter(|t| t.written < t.target)
                .map(|_| g)
        } else {
            None
        };
        self.state.selection = Selection {
            events: ids,
            measure: Some(measure),
            voice: Some(voice),
            group,
            ..Default::default()
        };
        Ok(())
    }

    fn append_position(
        &mut self,
        index: usize,
        voice: VoiceId,
        stay: bool,
    ) -> Result<Option<usize>> {
        let music = self.state.score.music()?;
        let m = &music.measures[index];
        if m.voices.get(&voice).is_some_and(|nodes|matches!(nodes.as_slice(),[Node::Event(e)] if matches!(e.kind,EventKind::BarRest|EventKind::BlankBar))) && stay {
            let music=self.state.score.music_mut()?;
            crate::bars::blocks::edit_member(music,&mut self.ids,voice,index)?;
            music.measures[index].voices.insert(voice,vec![]);
            return Ok(Some(index));
        }
        if stay {
            return Ok(Some(index));
        }
        let times = timing(&self.state.score)?;
        if times
            .total(m.id, voice)
            .zip(times.capacity(m.id))
            .is_none_or(|(a, b)| a < b)
        {
            return Ok(Some(index));
        }
        if let Some(next) = music.measures.get(index + 1) {
            if let Some(first) = next
                .voices
                .get(&voice)
                .and_then(|seq| seq.first())
                .and_then(|n| edge(n, false))
            {
                self.state.selection = Selection {
                    voice: Some(voice),
                    measure: Some(next.id),
                    events: vec![first],
                    ..Default::default()
                };
                self.warnings
                    .push("下一小节已有内容，请选择插入或覆盖".into());
                return Ok(None);
            }
        } else {
            self.insert_measure(None, Some(voice), true, true)?;
        }
        Ok(Some(index + 1))
    }
}
