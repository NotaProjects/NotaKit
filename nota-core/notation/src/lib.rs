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
    pub numbers: Vec<BarNumber>,
    pub index: Index<'a>,
    pub notes: BTreeMap<NoteId, WrittenPitch>,
    pub staves: BTreeMap<EventId, StaffId>,
    pub beams: BTreeMap<EventId, u32>,
    pub empty: BTreeMap<(MeasureId, VoiceId), u32>,
    pub rests: BTreeMap<MeasureId, usize>,
}

/// 自动编号仅用于排版，不占用原谱记号或事件 ID。
#[derive(Clone, Debug, Default)]
pub struct BarNumber {
    pub text: String,
    pub always: bool,
}
pub fn bar_numbers(music: &Music, mode: BarNumbers) -> Vec<BarNumber> {
    let mut next = 1u64;
    music.measures.iter().enumerate().map(|(i, bar)| {
        let explicit = bar.number.as_deref();
        if let Some(n) = explicit.and_then(|s| s.parse::<u32>().ok()) {
            next = u64::from(n);
        }
        let number = next;
        if !bar.pickup { next += 1; }
        let show = match mode {
            BarNumbers::Off => false,
            BarNumbers::System => i > 0 && !bar.pickup,
            BarNumbers::Every(step) => !bar.pickup && number.saturating_sub(1) % u64::from(step.get()) == 0,
        };
        if mode == BarNumbers::Off || (!show && explicit.is_none()) {
            return BarNumber::default();
        }
        BarNumber {
            text: explicit.map(str::to_owned).unwrap_or_else(||number.to_string()),
            always: explicit.is_some() || mode != BarNumbers::System,
        }
    }).collect()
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
    derive_indexed(score, timing, music.index()?, 0..music.measures.len())
}

/// 保留全谱编号、谱表和休止折叠信息。变音状态和符杠按小节推导。
pub fn derive_indexed<'a>(
    score: &'a NotaScore, timing: &Timing, index: Index<'a>, bars: std::ops::Range<usize>,
) -> Result<Notation<'a>> {
    let music = score.music()?;
    let voices: BTreeMap<_, _> = music.voices().map(|v| (v.id, v.staff)).collect();
    let mut out = Notation { numbers: bar_numbers(music, score.print.bar_numbers), ..Default::default() };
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
    pitch::assign(music, &index, timing, &mut out, &bars)?;
    beams::assign(music, &index, timing, &mut out, &bars)?;
    out.rests = rests::runs(music, &index)?;
    out.index = index;
    Ok(out)
}

/// 偶发和弦、和弦与单音交替都沿用旋律短线，密集行才统一延长。
pub fn dense_chords(chords: usize, pitched: usize) -> bool {
    chords >= 2 && chords > pitched / 2
}
