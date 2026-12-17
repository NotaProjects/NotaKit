use crate::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pitch {
    pub step: char,
    pub alter: i8,
    pub octave: i8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accidental {
    #[default]
    Auto,
    Force,
    Courtesy,
}
/// 单音的书写外形。节奏音符由 EventKind::Rhythm 表示。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Notehead {
    #[default]
    Normal,
    X,
    Plus,
    CircleX,
    Diamond,
    Triangle,
    Square,
    Slash,
    SlashDiamond,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: NoteId,
    pub pitch: Pitch,
    pub accidental: Accidental,
    pub head: Notehead,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    Chord(Vec<Note>),
    Rest,
    Rhythm,
    Blank,
    Skip,
    BarRest,
    BlankBar,
    RepeatBar,
    RepeatBeat,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: EventId,
    pub kind: EventKind,
    pub duration: Option<Duration>,
    pub staff: Option<StaffId>,
    pub hidden: bool,
    pub before: Vec<Event>,
    pub after: Vec<Event>,
}
impl Event {
    pub fn new(id: EventId, kind: EventKind, duration: Option<Duration>) -> Self {
        Self {
            id,
            kind,
            duration,
            staff: None,
            hidden: false,
            before: vec![],
            after: vec![],
        }
    }
    pub fn can_anchor_slur(&self) -> bool {
        matches!(self.kind, EventKind::Rhythm) || !self.notes().is_empty()
    }
    pub fn notes(&self) -> &[Note] {
        match &self.kind {
            EventKind::Chord(notes) => notes,
            _ => &[],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Node {
    Event(Event),
    Tuplet(Tuplet),
    Tremolo(Tremolo),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tuplet {
    pub id: GroupId,
    pub actual: u16,
    pub normal: u16,
    pub unit: u16,
    pub bracket: Option<bool>,
    pub children: Vec<Node>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tremolo {
    pub id: GroupId,
    pub strokes: u8,
    pub events: [Event; 2],
}
