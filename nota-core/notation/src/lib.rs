//! 从原谱与精确拍位推导可重新计算的记谱结果。几何留给各视图。
use nota_score::*;
use std::collections::BTreeMap;

pub mod symbols;

#[derive(Clone, Copy, Debug)]
pub struct WrittenPitch {
    pub degree: u8,
    pub octave: i8,
    pub numeric: Option<i8>,
    pub staff: Option<i8>,
}

#[derive(Default)]
pub struct Notation<'a> {
    pub index: Index<'a>,
    pub notes: BTreeMap<NoteId, WrittenPitch>,
    pub staves: BTreeMap<EventId, StaffId>,
    pub beams: BTreeMap<EventId, u32>,
    pub empty: BTreeMap<(MeasureId, VoiceId), u32>,
    pub rests: BTreeMap<MeasureId, usize>,
}

pub fn stacked(event: &Event) -> Vec<&Note> {
    let mut notes = event.notes().iter().collect::<Vec<_>>();
    notes.sort_by_key(|n| {
        let p = n.pitch;
        let step = "CDEFGAB".find(p.step).unwrap_or_default();
        (
            12 * i16::from(p.octave) + [0, 2, 4, 5, 7, 9, 11][step] + i16::from(p.alter),
            step,
        )
    });
    notes
}

mod beams;
mod pitch;
mod rests;

pub fn derive<'a>(score: &'a NotaScore, timing: &Timing) -> Result<Notation<'a>> {
    let music = score.music()?;
    let index = music.index()?;
    let voices: BTreeMap<_, _> = music.voices().map(|v| (v.id, v.staff)).collect();
    let mut out = Notation::default();
    for (&id, loc) in &index.events {
        let staff = loc
            .event
            .staff
            .or_else(|| {
                loc.grace
                    .and_then(|parent| index.events[&parent].event.staff)
            })
            .unwrap_or(voices[&loc.voice]);
        out.staves.insert(id, staff);
    }
    for bar in &music.measures {
        for (&voice, nodes) in &bar.voices {
            if nodes.is_empty() {
                let id = (1 << 31) + out.empty.len() as u32;
                out.empty.insert((bar.id, voice), id);
            }
        }
    }
    pitch::assign(music, &index, timing, &mut out)?;
    beams::assign(music, &index, timing, &mut out)?;
    out.rests = rests::runs(music, &index)?;
    out.index = index;
    Ok(out)
}

/// 偶发和弦、和弦与单音交替都沿用旋律短线，密集行才统一延长。
pub fn dense_chords(chords: usize, pitched: usize) -> bool {
    chords >= 2 && chords > pitched / 2
}
