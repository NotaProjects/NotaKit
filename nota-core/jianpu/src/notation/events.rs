//! 展开的是增时线或连续休止数字，每一段携带同一个来源和自己的精确起点。
use super::{row::Row, Reader, ZERO};
use crate::view::{Answer, Slot};
use nota_projection::{
    view::ast::{MusicElement as El, NoteElement, Sound, StackedNote, SustainElement},
    Accidental,
};
use nota_score::{self as s, *};

pub(super) fn blank() -> NoteElement {
    NoteElement {
        annotation_marks: vec![],
        pitch: 0,
        sound: Sound::Rest,
        hidden: true,
        placeholder: None,
        lyric_anchor: false,
        octave: 0,
        duration: 4,
        dots: 0,
        accidental: None,
        ornaments: vec![],
        grace_before: vec![],
        grace_after: vec![],
        stack: None,
        multi_rest: None,
        annotation: None,
        chord: None,
        chord_upper: None,
        key_label: None,
        annotation_source: None,
        chord_source: None,
        code: String::new(),
        source: ZERO,
    }
}

fn sustain() -> El {
    El::Sustain(SustainElement {
        duration: 4,
        lyric_anchor: false,
        ornaments: vec![],
        annotation: None,
        chord: None,
        chord_upper: None,
        annotation_source: None,
        chord_source: None,
        code: String::new(),
        source: ZERO,
    })
}

fn accidental(value: i8) -> Accidental {
    match value {
        ..=-2 => Accidental::DoubleFlat,
        -1 => Accidental::Flat,
        0 => Accidental::Natural,
        1 => Accidental::Sharp,
        _ => Accidental::DoubleSharp,
    }
}
impl Reader<'_> {
    fn digit(&self, e: &Event) -> NoteElement {
        let mut note = blank();
        note.hidden = e.hidden
            || matches!(
                e.kind,
                EventKind::Skip | EventKind::Blank | EventKind::BlankBar
            );
        note.placeholder = Some(e.hidden || e.kind == EventKind::Skip);
        note.lyric_anchor = !note.hidden;
        let d = e.duration.unwrap_or_default();
        note.duration = d.unit.into();
        note.dots = d.dots.into();
        let mut digits = nota_notation::stacked(e).into_iter().map(|n| {
            let p = self.notation.notes[&n.id];
            StackedNote {
                pitch: p.degree.into(),
                octave: p.octave.into(),
                accidental: p.numeric.map(accidental),
            }
        });
        if let Some(bottom) = digits.next() {
            note.sound = Sound::Note;
            note.pitch = bottom.pitch;
            note.octave = bottom.octave;
            note.accidental = bottom.accidental;
            let upper: Vec<_> = digits.collect();
            if !upper.is_empty() {
                note.stack = Some(upper);
            }
        } else if e.kind == EventKind::Rhythm {
            note.pitch = 9;
            note.sound = Sound::Rhythm;
        }
        note.grace_before = e.before.iter().map(|g| self.digit(g)).collect();
        note.grace_after = e.after.iter().map(|g| self.digit(g)).collect();
        note
    }

    fn repeat_glyph(&self, e: &Event, at: usize, voice: VoiceId) -> &'static str {
        if e.kind == EventKind::RepeatBeat {
            return "repeatBarSlash";
        }
        for g in &self.music.groups {
            if g.kind == BarGroupKind::RepeatBars
                && g.voice == voice
                && (self.bars[&g.start]..=self.bars[&g.end]).contains(&at)
            {
                return match self.bars[&g.end] - self.bars[&g.start] + 1 {
                    2 => "repeat2Bars",
                    4 => "repeat4Bars",
                    _ => "repeat1Bar",
                };
            }
        }
        "repeat1Bar"
    }
}

impl Row {
    pub fn sequence(&mut self, r: &Reader, i: usize, nodes: &[s::Node]) -> Result<()> {
        for node in nodes {
            match node {
                s::Node::Event(e) => self.event(r, i, e, false)?,
                s::Node::Tremolo(t) => {
                    for e in &t.events {
                        self.event(r, i, e, true)?;
                    }
                }
                s::Node::Tuplet(t) => {
                    let start = self.ids.len();
                    self.sequence(r, i, &t.children)?;
                    if start < self.ids.len() {
                        self.tuplet(t, start);
                    }
                }
            }
        }
        Ok(())
    }
    fn event(&mut self, r: &Reader, i: usize, e: &Event, tremolo: bool) -> Result<()> {
        if r.notation.staves.get(&e.id) != Some(&self.lane.staff) {
            return Ok(());
        }
        let time = r.time.events[&e.id];
        let id = Some(e.id.0);
        let mut slot = Slot {
            measure: i,
            start: time.start,
            length: time.length,
            answer: match e.kind {
                EventKind::BlankBar => Some(Answer::Measure),
                EventKind::Blank => Some(Answer::Timed),
                _ => None,
            },
            ..Default::default()
        };
        let mut note = r.digit(e);
        let repeat = matches!(e.kind, EventKind::RepeatBar | EventKind::RepeatBeat);
        if let Some(&n) = r.notation.rests.get(&time.measure) {
            note.multi_rest = Some(n as f64);
        } else if repeat && !note.hidden {
            note.ornaments.push(super::labels::ornament(
                r.repeat_glyph(e, i, self.lane.voice),
                None,
            ));
        }
        if note.hidden || repeat || note.multi_rest.is_some() {
            self.push(El::Note(note), id, slot);
            return Ok(());
        }
        // 双音震音的两个端点各占书写值的一半。连音仅缩放实际拍位，简谱字形仍按书写值。
        let written = e.duration.unwrap_or_default();
        note.duration = u32::from(written.unit) * if tremolo { 2 } else { 1 };
        let duration = if e.kind == EventKind::BarRest {
            time.length.unwrap_or(Fraction::new(1, 4)?)
        } else if tremolo {
            written.value()?.checked_div(Fraction::new(2, 1)?)?
        } else {
            written.value()?
        };
        let quarter = Fraction::new(1, 4)?;
        if duration < quarter || (note.duration >= 4 && e.kind != EventKind::BarRest) {
            if e.kind == EventKind::BarRest && duration > Fraction::ZERO {
                let den = duration.denominator();
                if den <= 128 && duration.numerator() == 1 {
                    note.duration = den as u32;
                }
            }
            self.push(El::Note(note), id, slot);
            return Ok(());
        }
        let mut left = duration;
        let mut first = true;
        while left > Fraction::ZERO {
            let mut unit = 4;
            while unit < 128 && Fraction::new(1, unit)? > left {
                unit *= 2;
            }
            let mut piece = Fraction::new(1, unit)?.min(left);
            let mut dots = 0;
            for _ in 0..2 {
                let delta = piece.checked_div(Fraction::new(if dots == 0 { 2 } else { 6 }, 1)?)?;
                if left == piece.checked_add(delta)? {
                    piece = left;
                    dots += 1;
                    break;
                }
                if left > piece
                    && left < piece.checked_mul(Fraction::new(2, 1)?)?
                    && piece.checked_add(delta)? < left
                {
                    piece = piece.checked_add(delta)?;
                    dots += 1;
                } else {
                    break;
                }
            }
            slot.length = time
                .length
                .map(|n| n.checked_mul(piece)?.checked_div(duration))
                .transpose()?;
            if first || note.sound == Sound::Rest || unit > 4 {
                note.duration = unit as u32;
                note.dots = dots;
                note.lyric_anchor = first;
                self.push(El::Note(note.clone()), id, slot);
            } else {
                self.push(sustain(), id, slot);
            }
            first = false;
            slot.continuation = true;
            left = left.checked_sub(piece)?;
            if let (Some(start), Some(length)) = (slot.start, slot.length) {
                slot.start = Some(start.checked_add(length)?);
            }
        }
        Ok(())
    }
}
