use crate::{
    events::groups::{edge, range},
    locate::{Slot, Target},
    session::Transaction,
    Command, Selection,
};
use nota_score::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum TupletAction {
    Apply {
        actual: u16,
        normal: u16,
        bracket: Option<bool>,
        #[serde(default)]
        preserve: bool,
    },
    Extend {
        group: GroupId,
    },
    Remove {
        group: GroupId,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TupletInfo {
    pub id: GroupId,
    pub first: EventId,
    pub last: EventId,
    pub count: u16,
    pub normal: u16,
    pub unit: u16,
    pub bracket: Option<bool>,
    pub remaining: Fraction,
    pub extend_reason: Option<String>,
}

fn remaining(t: &Tuplet) -> Result<Fraction> {
    let target = Fraction::new(t.actual.into(), t.unit.into())?;
    target.checked_sub(written_duration(&t.children)?.min(target))
}

pub(crate) fn check_capacity(music: &Music, group: GroupId, nodes: &[Node]) -> Result<()> {
    let slot = Slot::find(music, Target::Group(group))?;
    fits(&slot.nodes(music)[slot.index], nodes)
}
fn fits(node: &Node, nodes: &[Node]) -> Result<()> {
    let Node::Tuplet(t) = node else {
        return Err("需要连音组".into());
    };
    let left = remaining(t)?;
    if left == Fraction::ZERO {
        return Err("连音组已满".into());
    }
    if written_duration(nodes)? > left {
        return Err("时值超过连音组剩余容量".into());
    }
    Ok(())
}

pub(crate) fn absorb_target(music: &Music, group: GroupId) -> Result<EventId> {
    let slot = Slot::find(music, Target::Group(group))?;
    next_event(slot.nodes(music), slot.index)
}
fn next_event(seq: &[Node], i: usize) -> Result<EventId> {
    let next = seq
        .get(i + 1)
        .ok_or("本层没有后续音，请选中连音组继续录入")?;
    fits(&seq[i], std::slice::from_ref(next))?;
    edge(next, true).ok_or_else(|| "找不到后续音".into())
}

fn info(seq: &[Node], i: usize) -> Result<TupletInfo> {
    let node = &seq[i];
    let Node::Tuplet(t) = node else {
        return Err("需要连音组".into());
    };
    Ok(TupletInfo {
        id: t.id,
        first: edge(node, false).ok_or("空连音组")?,
        last: edge(node, true).ok_or("空连音组")?,
        count: t.actual,
        normal: t.normal,
        unit: t.unit,
        bracket: t.bracket,
        remaining: remaining(t)?,
        extend_reason: next_event(seq, i).err(),
    })
}

#[derive(Default, Serialize)]
pub struct Tuplets {
    pub existing: Option<TupletInfo>,
    pub adjacent: Option<TupletInfo>,
    pub resume: Option<GroupId>,
}

pub(super) fn groups(
    music: &Music,
    index: &super::Positions,
    events: &[EventId],
) -> Result<Tuplets> {
    let mut out = Tuplets::default();
    let Some(&start) = events.first() else {
        return Ok(out);
    };
    let end = *events.last().unwrap();
    let mut slot = index.event(start)?.slot.clone();
    let seq = slot.nodes(music);
    if events.len() == 1 && slot.index > 0 && edge(&seq[slot.index], false) == Some(start) {
        if let Node::Tuplet(_) = seq[slot.index - 1] {
            let prev = info(seq, slot.index - 1)?;
            if prev.extend_reason.is_none() {
                out.adjacent = Some(prev)
            }
        }
    }
    while let Some(parent) = slot.parents.pop() {
        slot.index = parent;
        let group = info(slot.nodes(music), parent)?;
        if events.len() == 1
            && start == group.last
            && group.remaining > Fraction::ZERO
            && out.resume.is_none()
        {
            out.resume = Some(group.id);
        }
        if (events.len() == 1
            || (start == group.first && index.event(group.last)?.order <= index.event(end)?.order))
            && (out.existing.is_none() || end == group.last && events.len() > 1)
        {
            out.existing = Some(group);
        }
    }
    Ok(out)
}

pub(super) fn check_tuplet(m: &Music, start: EventId, end: EventId) -> Result<()> {
    let (slot, a, b) = range(m, start, end)?;
    written_duration(&slot.nodes(m)[a..=b])?;
    Ok(())
}

impl Transaction {
    pub(crate) fn edit_tuplet(
        &mut self,
        events: Vec<EventId>,
        action: TupletAction,
        previous: &NotaScore,
    ) -> Result<()> {
        let music = previous.music()?;
        let idx = super::Positions::new(music);
        let (start, end) = idx.contiguous(&events)?;
        let Tuplets {
            existing, adjacent, ..
        } = groups(music, &idx, &events)?;
        let mut focus = end;
        let mut commands = vec![];
        match action {
            TupletAction::Extend { group } => {
                if !existing.iter().chain(&adjacent).any(|g| g.id == group) {
                    return Err("连音组不在当前选区".into());
                }
                focus = absorb_target(music, group)?;
                commands.push(Command::AbsorbNext { group });
            }
            TupletAction::Remove { group } => {
                if existing.as_ref().is_none_or(|g| g.id != group) {
                    return Err("请选择已有连音组".into());
                }
                commands.push(Command::Ungroup { group });
            }
            TupletAction::Apply {
                actual,
                normal,
                bracket,
                preserve,
            } => {
                if !(1..1000).contains(&actual) || !(1..1000).contains(&normal) {
                    return Err("连音比例须为 1 至 999 的整数".into());
                }
                let (start, unit, bracket) = if let Some(g) = existing {
                    if events.len() == 1 {
                        focus = g.last
                    }
                    let bracket = if preserve { g.bracket } else { bracket };
                    if (g.count, g.normal, g.last) == (actual, normal, focus) {
                        return self.run(
                            Command::SetTupletBracket {
                                group: g.id,
                                bracket,
                            },
                            previous,
                        );
                    }
                    commands.push(Command::Ungroup { group: g.id });
                    (g.first, g.unit, bracket)
                } else {
                    (
                        start,
                        music
                            .index()?
                            .event(start)?
                            .event
                            .duration
                            .ok_or("需要书写时值")?
                            .unit,
                        bracket,
                    )
                };
                check_tuplet(music, start, focus)?;
                commands.push(Command::Tuplet {
                    start,
                    end: focus,
                    actual,
                    normal,
                    bracket,
                    unit,
                });
            }
        }
        self.run(Command::Batch { commands }, previous)?;
        self.state.selection = Selection {
            events: vec![focus],
            group: self.state.selection.group,
            ..Default::default()
        };
        Ok(())
    }
}
