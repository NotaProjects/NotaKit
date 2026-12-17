use crate::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub id: MarkId,
    pub kind: MarkKind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scope {
    Global,
    Staff(StaffId),
    Voice(VoiceId),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    Before(EventId),
    After(EventId),
    Fixed(MeasureId, Fraction),
    Start(MeasureId),
    End(MeasureId),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarkKind {
    Point {
        scope: Scope,
        anchor: Anchor,
        name: String,
        args: Vec<String>,
    },
    Navigation {
        anchor: Anchor,
        name: String,
        label: Option<String>,
        target: Option<MarkId>,
        coda: Option<MarkId>,
    },
    Range {
        name: String,
        args: Vec<String>,
        start: EventId,
        end: EventId,
    },
    Ending {
        start: BoundaryId,
        end: BoundaryId,
        passes: Vec<u16>,
    },
    Tie {
        from: NoteId,
        to: NoteId,
    },
    Finger {
        note: NoteId,
        text: String,
    },
    Lyric {
        start: EventId,
        end: Option<EventId>,
        verse: u16,
        text: String,
        position: Option<String>,
    },
}
