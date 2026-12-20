mod positions;
pub use positions::*;
mod capabilities;
mod tuplets;
use crate::{session::Transaction, Command, Input, InputKind, Position, Selection};
pub use capabilities::*;
use nota_score::*;
use serde::{Deserialize, Serialize};
pub use tuplets::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EraseMode {
    Rest,
    Remove,
    Backspace,
    Tone,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WriteMode {
    Overwrite,
    ToggleTone,
    Pitch,
    Confirm,
    Enter(Position),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteIntent {
    pub mode: WriteMode,
    pub event: EventId,
    pub note: Option<NoteId>,
    pub input: Input,
    #[serde(default)]
    pub natural: bool,
    #[serde(default)]
    pub events: Vec<EventId>,
}

fn tone(event: &Event, note: Option<NoteId>) -> Result<Option<&Note>> {
    match note {
        Some(id) => event
            .notes()
            .iter()
            .find(|n| n.id == id)
            .map(Some)
            .ok_or_else(|| "单音不属于所选事件".into()),
        None => Ok(event.notes().last()),
    }
}

impl WriteIntent {
    pub fn plan(self, music: &Music) -> Result<Command> {
        use Command::*;
        let Self {
            mode,
            event,
            note,
            mut input,
            natural,
            events,
        } = self;
        let index = music.index()?;
        let loc = index.event(event)?;
        let e = loc.event;
        let empty = Batch { commands: vec![] };
        if let WriteMode::Enter(at) = mode {
            if at.overwrite && matches!(e.kind, EventKind::BarRest | EventKind::BlankBar) {
                return Ok(Insert {
                    at: Position {
                        before: Some(event),
                        overwrite: true,
                        ..Default::default()
                    },
                    input,
                });
            }
            if e.kind != EventKind::BlankBar {
                return Ok(Insert { at, input });
            }
            return Ok(Replace { event, input });
        }
        let pitch = match &input.kind {
            InputKind::Chord(notes) if notes.len() == 1 => Some(notes[0]),
            InputKind::Rhythm | InputKind::Rest => None,
            _ => return Err("请输入单音、节奏或休止".into()),
        };
        if matches!(mode, WriteMode::Confirm) {
            let slot = crate::locate::Slot::find(music, crate::locate::Target::Event(event))?;
            let related = music.marks.iter().any(|m| match m.kind {
                MarkKind::Tie { from, to } => e.notes().iter().any(|n| n.id == from || n.id == to),
                MarkKind::Lyric { start, end, .. } => {
                    pitch.is_none() && (start == event || end == Some(event))
                }
                _ => false,
            });
            if loc.grace.is_some()
                || !slot.parents.is_empty()
                || !matches!(slot.nodes(music)[slot.index], Node::Event(_))
                || e.duration.is_none()
                || !e.before.is_empty()
                || !e.after.is_empty()
                || e.notes().len() > 1
                || related
                || !matches!(
                    e.kind,
                    EventKind::Chord(_) | EventKind::Rhythm | EventKind::Rest
                )
            {
                return Err("和弦、音组或关联事件不能直接替换".into());
            }
        }
        let target = tone(e, note)?;
        if matches!(mode, WriteMode::Pitch) && (target.is_none() || pitch.is_none()) {
            return Err("请选择要修改的单音".into());
        }
        if let Some(pitch) = pitch {
            if let Some(n) = target {
                if matches!(mode, WriteMode::ToggleTone) {
                    return Ok(match e.notes().iter().find(|n| n.pitch == pitch) {
                        None => AddNote { event, pitch },
                        Some(n) if e.notes().len() > 1 => DeleteNote { note: n.id },
                        _ => empty,
                    });
                }
                let note = n.id;
                let mut commands = vec![SetPitch { note, pitch }];
                if natural && pitch.alter == 0 {
                    commands.push(SetAccidental {
                        note,
                        accidental: Accidental::Force,
                    });
                }
                return Ok(Batch { commands });
            }
        } else if matches!(mode, WriteMode::ToggleTone) {
            return Err("和弦模式需要单音".into());
        }
        if matches!(input.kind, InputKind::Rhythm) && events.len() > 1 {
            if !events.contains(&event) {
                return Err("焦点不在选区内".into());
            }
            let mut commands = Vec::new();
            for event in events.into_iter().rev() {
                let old = index.event(event)?.event;
                if old.kind != EventKind::Rhythm {
                    commands.push(Replace {
                        event,
                        input: Input {
                            kind: InputKind::Rhythm,
                            duration: if old.kind == EventKind::BarRest {
                                None
                            } else {
                                old.duration.or(input.duration)
                            },
                        },
                    });
                }
            }
            return Ok(Batch { commands });
        }
        if matches!(input.kind, InputKind::Rest)
            && matches!(e.kind, EventKind::BarRest | EventKind::Rest)
            || matches!(input.kind, InputKind::Rhythm) && e.kind == EventKind::Rhythm
        {
            return Ok(empty);
        }
        if e.kind != EventKind::BlankBar {
            input.duration = if e.kind == EventKind::BarRest {
                None
            } else {
                e.duration.or(input.duration)
            };
        }
        Ok(Replace { event, input })
    }
}

impl Transaction {
    pub(crate) fn erase(
        &mut self,
        events: Vec<EventId>,
        note: Option<NoteId>,
        mode: EraseMode,
        previous: &NotaScore,
    ) -> Result<()> {
        let first = *events.first().ok_or("请选择要删除的事件")?;
        let music = previous.music()?;
        let index = music.index()?;
        let start = index.event(first)?;
        if matches!(mode, EraseMode::Tone | EraseMode::Rest) {
            if let ([_], Some(id)) = (events.as_slice(), note) {
                tone(start.event, Some(id))?;
                if start.event.notes().len() > 1 {
                    return self.run(Command::DeleteNote { note: id }, previous);
                }
            }
            if matches!(mode, EraseMode::Tone) {
                return Err("请选择和弦内的单音".into());
            }
            return self.run(Command::ReplaceWithRests { events }, previous);
        }
        let measure = music.measures[start.measure].id;
        let voice = start.voice;
        self.run(Command::DeleteEvents { events }, previous)?;
        let updated = self.state.score.music()?.index()?;
        let kept = |id: &&EventId| {
            updated
                .events
                .get(id)
                .is_some_and(|l| l.voice == voice && l.measure == start.measure)
        };
        let before = index.sequence[..start.order].iter().rev().find(kept);
        let cursor = if matches!(mode, EraseMode::Backspace) {
            before
        } else {
            index.sequence[start.order..].iter().find(kept).or(before)
        };
        self.state.selection = Selection {
            events: cursor.copied().into_iter().collect(),
            measure: Some(measure),
            voice: Some(voice),
            ..Default::default()
        };
        Ok(())
    }
}
