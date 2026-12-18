use crate::locate::{event_mut, Slot, Target};
use crate::session::Transaction;
use crate::{Input, InputKind, Selection};
use nota_score::*;

pub(crate) fn note(ids: &mut Ids, pitch: Pitch) -> Note {
    Note {
        id: ids.alloc(),
        pitch,
        accidental: Accidental::Auto,
        head: Notehead::Normal,
    }
}

impl Input {
    pub(crate) fn event(self, ids: &mut Ids) -> Event {
        use InputKind::*;
        let kind = match self.kind {
            Chord(pitches) => EventKind::Chord(pitches.into_iter().map(|p| note(ids, p)).collect()),
            Rest => EventKind::Rest,
            Rhythm => EventKind::Rhythm,
            Blank => EventKind::Blank,
            Skip => EventKind::Skip,
            BarRest => EventKind::BarRest,
            BlankBar => EventKind::BlankBar,
            RepeatBeat => EventKind::RepeatBeat,
            RepeatBar => EventKind::RepeatBar,
        };
        Event::new(ids.alloc(), kind, self.duration)
    }
}

impl Transaction {
    pub(crate) fn replace(&mut self, id: EventId, input: Input) -> Result<()> {
        let music = self.state.score.music()?;
        let p = music.index()?;
        let old = p.event(id)?;
        let was_pitched = !old.event.notes().is_empty();
        let m = old.measure;
        let voice = old.voice;
        // 全小节休止没有书写时值，直接填音时沿用它的实际时长。
        let span = if old.event.kind == EventKind::BarRest
            && input.duration.is_none()
            && matches!(input.kind, InputKind::Chord(_) | InputKind::Rhythm)
        {
            Some(
                timing(&self.state.score)?
                    .events
                    .get(&id)
                    .and_then(|t| t.length)
                    .ok_or("该小节时长未定，请先指定拍号")?,
            )
        } else {
            None
        };
        let music = self.state.score.music_mut()?;
        crate::bars::blocks::edit_member(music, &mut self.ids, voice, m)?;
        let Event { kind, duration, .. } = input.event(&mut self.ids);
        let e = event_mut(music, id)?;
        if !matches!(kind, EventKind::Chord(_))
            && was_pitched
            && (!e.before.is_empty() || !e.after.is_empty())
        {
            e.before.clear();
            e.after.clear();
            self.warnings
                .push("主音已改为无音高事件，已移除其倚音".into());
        }
        e.kind = kind;
        e.duration = duration;
        if e.kind != EventKind::Rest && e.kind != EventKind::BarRest {
            e.hidden = false;
        }
        if let Some(length) = span {
            let slot = Slot::find(music, Target::Event(id))?;
            crate::timing::fit_duration(music, &slot, length, &mut self.ids)?;
        }
        self.state.selection = Selection {
            events: vec![id],
            ..Default::default()
        };
        Ok(())
    }

    pub(crate) fn note_mut(&mut self, id: NoteId) -> Result<&mut Note> {
        let music = self.state.score.music_mut()?;
        let &(event, i) = music.index()?.notes.get(&id).ok_or("找不到单音")?;
        self.state.selection = Selection {
            events: vec![event],
            note: Some(id),
            ..Default::default()
        };
        let EventKind::Chord(notes) = &mut event_mut(music, event)?.kind else {
            return Err("找不到单音".into());
        };
        Ok(&mut notes[i])
    }

    pub(crate) fn grace(&mut self, id: EventId, after: bool, input: Input) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let main = event_mut(music, id)?;
        let grace = input.event(&mut self.ids);
        self.state.selection = Selection {
            events: vec![grace.id],
            ..Default::default()
        };
        if after {
            main.after.push(grace);
        } else {
            main.before.push(grace);
        }
        Ok(())
    }
}
