use crate::{EventId, Fraction, GroupId, MarkId, MeasureId, Result, TupletTime, VoiceId};
use serde::Serialize;
use std::{cmp::Ordering, collections::BTreeMap};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Timing {
    pub events: BTreeMap<EventId, EventTime>,
    pub tuplets: BTreeMap<GroupId, TupletTime>,
    pub capacities: BTreeMap<MeasureId, Option<Fraction>>,
    pub totals: BTreeMap<MeasureId, BTreeMap<VoiceId, Option<Fraction>>>,
    pub issues: Vec<TimeIssue>,
}

impl Timing {
    pub fn total(&self, measure: MeasureId, voice: VoiceId) -> Option<Fraction> {
        *self.totals.get(&measure)?.get(&voice)?
    }

    pub fn capacity(&self, measure: MeasureId) -> Option<Fraction> {
        *self.capacities.get(&measure)?
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct EventTime {
    pub measure: MeasureId,
    pub voice: VoiceId,
    pub start: Option<Fraction>,
    pub length: Option<Fraction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum TimeIssueKind {
    Underfull,
    Overfull,
    IncompleteTuplet,
    ExcessTuplet,
    UnknownLength,
    MissingSource,
    MismatchedRepeat,
    OffBeat,
    UnclosedRepeat,
    MissingPass,
    MissingDirective,
    OutsideMeasure,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TimeIssue {
    pub kind: TimeIssueKind,
    pub measure: MeasureId,
    pub voice: Option<VoiceId>,
    pub event: Option<EventId>,
    pub group: Option<GroupId>,
    pub mark: Option<MarkId>,
    /// Absolute difference in whole notes. Tuplet issues use the local written units.
    pub difference: Option<Fraction>,
    pub message: String,
}

impl TimeIssue {
    pub(super) fn at(measure: MeasureId, kind: TimeIssueKind, message: impl Into<String>) -> Self {
        Self {
            measure,
            kind,
            message: message.into(),
            voice: None,
            event: None,
            group: None,
            mark: None,
            difference: None,
        }
    }

    pub(super) fn event(mut self, voice: VoiceId, event: EventId) -> Self {
        self.voice = Some(voice);
        self.event = Some(event);
        self
    }
}

impl Timing {
    pub(super) fn check_total(
        &mut self,
        measure: MeasureId,
        voice: VoiceId,
        group: Option<GroupId>,
        actual: Fraction,
        target: Fraction,
    ) -> Result<()> {
        use TimeIssueKind::*;
        let (kind, message, delta) = match (actual.cmp(&target), group.is_some()) {
            (Ordering::Less, false) => (Underfull, "小节缺拍", target.checked_sub(actual)?),
            (Ordering::Greater, false) => (Overfull, "小节超拍", actual.checked_sub(target)?),
            (Ordering::Less, true) => (IncompleteTuplet, "连音组还差", target.checked_sub(actual)?),
            (Ordering::Greater, true) => (ExcessTuplet, "连音组多出", actual.checked_sub(target)?),
            (Ordering::Equal, _) => return Ok(()),
        };
        self.issues.push(TimeIssue {
            group,
            voice: Some(voice),
            difference: Some(delta),
            ..TimeIssue::at(measure, kind, format!("{message} {delta}"))
        });
        Ok(())
    }
}
