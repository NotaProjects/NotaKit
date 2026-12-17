use super::groups::range;
use crate::{session::Transaction, Selection};
use nota_score::*;
use std::collections::BTreeSet;

impl Transaction {
    pub(crate) fn make_grace(&mut self, start: EventId, end: EventId, after: bool) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let (slot, a, b) = range(music, start, end)?;
        let seq = slot.sequence(music);
        let picked = seq
            .drain(a..=b)
            .map(|node| {
                let Node::Event(e) = node else {
                    return Err("请先拆开计时组，再转为倚音");
                };
                if e.notes().is_empty() || !e.before.is_empty() || !e.after.is_empty() {
                    return Err("倚音需要不含子倚音的有音高事件");
                }
                Ok(e)
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let index = if after {
            a.checked_sub(1).ok_or("后倚音前面没有主音")?
        } else {
            a
        };
        let Some(Node::Event(host)) = seq.get_mut(index) else {
            return Err("请选择有相邻主音的片段".into());
        };
        self.state.selection = Selection {
            events: picked.iter().map(|e| e.id).collect(),
            ..Default::default()
        };
        if after {
            host.after.extend(picked);
        } else {
            host.before.splice(0..0, picked);
        }
        Ok(())
    }

    pub(crate) fn move_to_voice(
        &mut self,
        start: EventId,
        end: EventId,
        voice: VoiceId,
    ) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let (slot, a, b) = super::groups::grouped_range(music, start, end)?;
        if voice == slot.voice {
            return Ok(());
        }
        if !slot.parents.is_empty() {
            return Err("请完整选择一个计时组再换声部".into());
        }
        let index = music.index()?;
        let ids = index
            .events
            .iter()
            .filter(|(_, p)| {
                let host = p.grace.unwrap_or(p.event.id);
                p.voice == slot.voice
                    && (index.events[&start].order..=index.events[&end].order)
                        .contains(&index.events[&host].order)
            })
            .map(|(id, _)| *id)
            .collect::<BTreeSet<_>>();
        let selected = index
            .sequence
            .iter()
            .copied()
            .filter(|e| ids.contains(e))
            .collect();
        let staff = music
            .voices()
            .find(|v| v.id == voice)
            .ok_or("找不到目标声部")?
            .staff;
        crate::bars::blocks::edit_member(music, &mut self.ids, slot.voice, slot.measure)?;
        let m = &mut music.measures[slot.measure];
        if m.voices.get(&voice).is_some_and(|seq| !seq.is_empty()) {
            return Err("目标声部在本小节已有内容".into());
        }
        let seq = m.voices.get_mut(&slot.voice).ok_or("找不到来源声部")?;
        let mut target = skips(&seq[..a], &mut self.ids)?;
        let placeholders = if b + 1 < seq.len() {
            skips(&seq[a..=b], &mut self.ids)?
        } else {
            vec![]
        };
        target.extend(seq.splice(a..=b, placeholders));
        let empty = seq.is_empty();
        m.voices.insert(voice, target);
        for mark in &mut music.marks {
            if let MarkKind::Point {
                scope,
                anchor: Anchor::Before(e) | Anchor::After(e),
                ..
            } = &mut mark.kind
            {
                if ids.contains(e) {
                    *scope = match scope {
                        Scope::Voice(_) => Scope::Voice(voice),
                        Scope::Staff(_) => Scope::Staff(staff),
                        Scope::Global => Scope::Global,
                    };
                }
            }
        }
        if empty && !music.marks.iter().any(|mark|matches!(mark.kind,MarkKind::Point{scope:Scope::Voice(v),anchor:Anchor::Start(id)|Anchor::End(id)|Anchor::Fixed(id,_),..} if v==slot.voice && id==m.id)){
            m.voices.remove(&slot.voice);
        }
        self.state.selection = Selection {
            events: selected,
            voice: Some(voice),
            measure: Some(m.id),
            ..Default::default()
        };
        Ok(())
    }
}

// 用等长空隙固定两边的拍位。保留连音比例，双音震音两端合计等于一个书写时值。
fn skips(seq: &[Node], ids: &mut Ids) -> Result<Vec<Node>> {
    seq.iter()
        .map(|node| {
            let duration = match node {
                Node::Event(e) => e.duration,
                Node::Tremolo(t) => t.events[0].duration,
                Node::Tuplet(t) => {
                    return Ok(Node::Tuplet(Tuplet {
                        id: ids.alloc(),
                        children: skips(&t.children, ids)?,
                        ..t.clone()
                    }))
                }
            };
            if duration.is_none() {
                return Err("无法为依赖拍位的事件生成空隙".into());
            }
            Ok(Node::Event(Event::new(
                ids.alloc(),
                EventKind::Skip,
                duration,
            )))
        })
        .collect()
}
