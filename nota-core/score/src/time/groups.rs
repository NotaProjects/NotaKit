use crate::{Duration, Event, Fraction, GroupId, Node, Result};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct TupletTime {
    /// Written durations include the children's ratios, but not this group's ratio.
    pub written: Fraction,
    pub target: Fraction,
}

pub(super) enum Tick<'a> {
    Event(&'a Event, Fraction),
    Tuplet(GroupId, TupletTime),
}

/// Only the text importer calls this for a missing unit. A committed tuplet keeps its unit.
pub fn infer_unit(actual: u16, children: &[Node]) -> Result<u16> {
    if actual == 0 || children.is_empty() {
        return Err("连音组需要正份数和至少一个成员".into());
    }
    let (written, mut unit) = scan(children, Fraction::ONE, &mut |_| Ok(()))?;
    while unit > 1 && Fraction::new(actual.into(), unit.into())? < written {
        unit /= 2;
    }
    Ok(unit)
}

fn smaller_base(value: Fraction) -> Result<u16> {
    let mut unit = 1;
    while unit < 128 && Fraction::new(1, unit.into())? > value {
        unit *= 2;
    }
    Ok(unit)
}

fn written(event: &Event) -> Result<Duration> {
    event
        .duration
        .ok_or_else(|| "连音和震音只能包含有书写时值的事件".to_string())
}

// Return the sum in the direct parent's units. Only the emitted event timings include
// enclosing factors. This keeps an inner tuplet's completeness independent of its parent.
pub(super) fn scan(
    nodes: &[Node],
    scale: Fraction,
    emit: &mut impl FnMut(Tick<'_>) -> Result<()>,
) -> Result<(Fraction, u16)> {
    let mut sum = Fraction::ZERO;
    let mut shortest = 1;
    for node in nodes {
        let (value, base) = match node {
            Node::Event(event) => {
                let duration = written(event)?;
                let value = duration.value()?;
                emit(Tick::Event(event, value.checked_mul(scale)?))?;
                (value, duration.unit)
            }
            Node::Tremolo(tremolo) => {
                let [a, b] = &tremolo.events;
                if written(a)? != written(b)? {
                    return Err("双音震音的两端必须使用相同的时值和附点".into());
                }
                let value = written(a)?.value()?;
                let half = value
                    .checked_mul(Fraction::new(1, 2)?)?
                    .checked_mul(scale)?;
                emit(Tick::Event(a, half))?;
                emit(Tick::Event(b, half))?;
                (value, smaller_base(value)?)
            }
            Node::Tuplet(group) => {
                if group.actual == 0 || group.normal == 0 || group.children.is_empty() {
                    return Err("连音组需要正份数和至少一个成员".into());
                }
                let base = Duration {
                    unit: group.unit,
                    dots: 0,
                }
                .value()?;
                let target = base.checked_mul(Fraction::new(group.actual.into(), 1)?)?;
                let ratio = Fraction::new(group.normal.into(), group.actual.into())?;
                let (written, _) = scan(&group.children, scale.checked_mul(ratio)?, emit)?;
                emit(Tick::Tuplet(group.id, TupletTime { written, target }))?;
                let value = written.checked_mul(ratio)?;
                (value, smaller_base(value)?)
            }
        };
        sum = sum.checked_add(value)?;
        shortest = shortest.max(base);
    }
    Ok((sum, shortest))
}
