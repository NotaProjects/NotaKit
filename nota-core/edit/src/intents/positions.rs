use crate::locate::Slot;
use nota_score::*;
use std::collections::HashMap;

// 位置只随文档变化。保留路径和声部内次序，不持有乐谱借用，也不复制节点。
#[derive(Default)]
pub(crate) struct Positions {
    items: HashMap<EventId, Position>,
    lanes: HashMap<VoiceId, Vec<EventId>>,
    pub links: HashMap<EventId, MarkId>,
}

pub(super) struct Position {
    pub slot: Slot,
    pub order: usize,
    pub anchor: bool,
    pub host: bool,
    pub blank: bool,
}

impl Positions {
    pub fn new(m: &Music) -> Self {
        let mut out = Self::default();
        for (measure, bar) in m.measures.iter().enumerate() {
            for (&voice, seq) in &bar.voices {
                out.scan(
                    seq,
                    &mut Slot {
                        measure,
                        voice,
                        parents: vec![],
                        index: 0,
                    },
                );
            }
        }
        for mark in &m.marks {
            if let MarkKind::Range { name, start, .. } = &mark.kind {
                if name == "slur" {
                    out.links.entry(*start).or_insert(mark.id);
                }
            }
        }
        out
    }
    fn scan(&mut self, seq: &[Node], slot: &mut Slot) {
        for (i, node) in seq.iter().enumerate() {
            slot.index = i;
            if let Node::Tuplet(group) = node {
                slot.parents.push(i);
                self.scan(&group.children, slot);
                slot.parents.pop();
            } else {
                for main in crate::locate::events(node) {
                    for e in main
                        .before
                        .iter()
                        .chain(std::iter::once(main))
                        .chain(&main.after)
                    {
                        let lane = self.lanes.entry(slot.voice).or_default();
                        self.items.insert(
                            e.id,
                            Position {
                                slot: slot.clone(),
                                order: lane.len(),
                                anchor: e.can_anchor_slur(),
                                host: e.id == main.id && !e.notes().is_empty(),
                                blank: e.kind == EventKind::BlankBar,
                            },
                        );
                        lane.push(e.id);
                    }
                }
            }
        }
    }
    /// 仅在能证明选中的事件和音头都存在时跳过全谱查找。
    pub(crate) fn covers(&self, music: &Music, selected: &crate::Selection) -> bool {
        let mut found = selected.note.is_none();
        for id in &selected.events {
            let Some(pos) = self.items.get(id) else {
                return false;
            };
            if let Some(note) = selected.note.filter(|_| !found) {
                let node = &pos.slot.nodes(music)[pos.slot.index];
                found = crate::locate::events(node).iter().any(|main| {
                    main.before
                        .iter()
                        .chain(std::iter::once(main))
                        .chain(&main.after)
                        .any(|event| event.id == *id && event.notes().iter().any(|n| n.id == note))
                });
            }
        }
        found
    }
    pub(super) fn event(&self, id: EventId) -> Result<&Position> {
        self.items.get(&id).ok_or_else(|| "找不到所选事件".into())
    }
    pub(super) fn contiguous(&self, events: &[EventId]) -> Result<(EventId, EventId)> {
        let start = *events.first().ok_or("请先选音")?;
        let a = self.event(start)?;
        if self.lanes[&a.slot.voice].get(a.order..a.order + events.len()) != Some(events) {
            return Err("请在同一声部连续选音".into());
        }
        Ok((start, *events.last().unwrap()))
    }
    pub(super) fn slur(&self, events: &[EventId]) -> Result<(EventId, EventId)> {
        let (start, mut end) = self.contiguous(events)?;
        let a = self.event(start)?;
        if events.len() == 1 {
            end = *self.lanes[&a.slot.voice]
                .get(a.order + 1)
                .ok_or("请选择两个端点")?;
        }
        if !a.anchor || !self.event(end)?.anchor {
            return Err("连线需要有音高或节奏的端点".into());
        }
        Ok((start, end))
    }
}
pub fn slur_endpoints(m: &Music, events: &[EventId]) -> Result<(EventId, EventId)> {
    Positions::new(m).slur(events)
}
