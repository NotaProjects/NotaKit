use crate::locate::{events, Slot, Target};
use crate::session::Transaction;
use nota_score::*;

pub(crate) enum Group {
    Tuplet { actual: u16, normal: u16, unit: u16, bracket: Option<bool> },
    Tremolo { strokes: u8 },
}

impl Transaction {
    pub(crate) fn make_group(&mut self, start: EventId, end: EventId, kind: Group) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let (slot, first, last) = range(music, start, end)?;
        let seq = slot.sequence(music);
        let mut children: Vec<_> = seq.drain(first..=last).collect();
        let id = self.ids.alloc();
        let node = match kind {
            Group::Tuplet {
                actual,
                normal,
                unit,
                bracket,
            } => Node::Tuplet(Tuplet {
                id,
                actual,
                normal,
                unit,
                bracket,
                children,
            }),
            Group::Tremolo { strokes } => {
                if children.len() != 2 {
                    return Err("双音震音需要两个相邻音组".into());
                }
                let (Some(Node::Event(b)), Some(Node::Event(a))) = (children.pop(), children.pop())
                else {
                    return Err("双音震音不能包含子组".into());
                };
                Node::Tremolo(Tremolo {
                    id,
                    strokes,
                    events: [a, b],
                })
            }
        };
        seq.insert(first, node);
        self.state.selection.group = Some(id);
        Ok(())
    }

    pub(crate) fn absorb_next(&mut self, group: GroupId) -> Result<()> {
        self.ensure_open(group)?;
        let music = self.state.score.music_mut()?;
        let slot = Slot::find(music, Target::Group(group))?;
        let seq = slot.sequence(music);
        if slot.index + 1 >= seq.len() {
            return Err("本层没有后续音，请选中连音组继续录入".into());
        }
        let next = seq.remove(slot.index + 1);
        let Node::Tuplet(t) = &mut seq[slot.index] else {
            return Err("需要连音组".into());
        };
        t.children.push(next);
        self.state.selection.group = Some(group);
        Ok(())
    }

    pub(crate) fn ensure_open(&self, group: GroupId) -> Result<()> {
        let tm = timing(&self.state.score)?;
        let t = tm.tuplets.get(&group).ok_or("找不到连音组")?;
        if t.written >= t.target {
            return Err("连音组已满".into());
        }
        Ok(())
    }

    pub(crate) fn ungroup(&mut self, group: GroupId, delete: bool) -> Result<()> {
        let music = self.state.score.music_mut()?;
        if let Some(i) = music.staff_groups.iter().position(|g| g.id == group) {
            let parts = crate::parts::staff_groups::DerivedParts::capture(music)?;
            music.staff_groups.remove(i);
            parts.rebuild(music, &mut self.ids)?;
            return Ok(());
        }
        if let Some(i) = music.groups.iter().position(|g| g.id == group) {
            let g = music.groups.remove(i);
            if delete {
                crate::bars::blocks::clear(music, &g)?;
            } else if g.kind == BarGroupKind::RepeatBars {
                return Err("请明确选择展开或移除整组重复记号".into());
            }
            return Ok(());
        }
        let slot = Slot::find(music, Target::Group(group))?;
        let seq = slot.sequence(music);
        let node = seq.remove(slot.index);
        if !delete {
            match node {
                Node::Tuplet(t) => {
                    seq.splice(slot.index..slot.index, t.children);
                }
                Node::Tremolo(t) => {
                    seq.splice(slot.index..slot.index, t.events.map(Node::Event));
                }
                _ => unreachable!(),
            }
        } else {
            super::remove::prune(seq);
            let root = music.measures[slot.measure]
                .voices
                .get_mut(&slot.voice)
                .unwrap();
            super::remove::prune(root);
        }
        Ok(())
    }
}

pub(crate) fn edge(node: &Node, last: bool) -> Option<EventId> {
    if let Node::Tuplet(t) = node {
        let child = if last {
            t.children.last()?
        } else {
            t.children.first()?
        };
        edge(child, last)
    } else {
        let e = if last {
            events(node).last()?
        } else {
            events(node).first()?
        };
        Some(e.id)
    }
}

pub(crate) fn range(
    music: &mut Music,
    start: EventId,
    end: EventId,
) -> Result<(Slot, usize, usize)> {
    let a = Slot::find(music, Target::Event(start))?;
    let b = Slot::find(music, Target::Event(end))?;
    if a.voice != b.voice || a.measure != b.measure {
        return Err("片段不能跨声部或跨小节".into());
    }
    // 选区可以完整包含子组。只允许从一个子组的第一个音到另一子组的最后一个音。
    let common = a
        .parents
        .iter()
        .zip(&b.parents)
        .take_while(|(x, y)| x == y)
        .count();
    let first = a.parents.get(common).copied().unwrap_or(a.index);
    let last = b.parents.get(common).copied().unwrap_or(b.index);
    let mut slot = a;
    slot.parents.truncate(common);
    let seq = slot.sequence(music);
    if first > last
        || edge(&seq[first], false) != Some(start)
        || edge(&seq[last], true) != Some(end)
    {
        return Err("不能截取已有计时组的一部分".into());
    }

    Ok((slot, first, last))
}

// 移动或复制完整的连音组时，保留组本身及其比例，避免将孩子直接插入父序列。
pub(crate) fn grouped_range(
    music: &mut Music,
    start: EventId,
    end: EventId,
) -> Result<(Slot, usize, usize)> {
    let (mut slot, mut a, mut b) = range(music, start, end)?;
    while !slot.parents.is_empty() && a == 0 && b + 1 == slot.sequence(music).len() {
        a = slot.parents.pop().unwrap();
        b = a;
    }
    Ok((slot, a, b))
}
