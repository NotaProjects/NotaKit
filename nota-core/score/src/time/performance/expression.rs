use super::written::Written;
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

type Place = (usize, Fraction);

fn anchor_place(
    anchor: &Anchor,
    timing: &Timing,
    numbers: &BTreeMap<MeasureId, usize>,
    place: &impl Fn(EventId) -> Place,
) -> Result<Place> {
    Ok(match *anchor {
        Anchor::Start(id) => (numbers[&id], Fraction::ZERO),
        Anchor::Fixed(id, t) => (numbers[&id], t),
        Anchor::End(id) => (numbers[&id] + 1, Fraction::ZERO),
        Anchor::Before(id) => place(id),
        Anchor::After(id) => {
            let (i, t) = place(id);
            (
                i,
                t.checked_add(timing.events[&id].length.unwrap_or_default())?,
            )
        }
    })
}

// 打击乐谱号改变整条谱表的音色。同一拍的其他声部按 Timing 定位，不依赖书写顺序。
#[derive(Default)]
pub(super) struct Instruments {
    voices: BTreeMap<VoiceId, (StaffId, bool)>,
    changes: BTreeMap<StaffId, BTreeMap<Place, bool>>,
}
impl Instruments {
    pub fn new(score: &NotaScore, music: &Music) -> Self {
        let mut result = Self::default();
        for v in music.voices() {
            let drum = score.view == View::Single
                || music
                    .staves()
                    .any(|s| s.id == v.staff && s.clef == Clef::Percussion);
            result.voices.insert(v.id, (v.staff, drum));
        }
        result
    }
    pub fn drum(&self, loc: &Location, timing: &Timing) -> bool {
        let (staff, initial) = self.voices[&loc.voice];
        let at = (
            loc.measure,
            timing.events[&loc.event.id].start.unwrap_or_default(),
        );
        self.changes
            .get(&staff)
            .and_then(|map| map.range(..=at).next_back())
            .map_or(initial, |(_, v)| *v)
    }
    fn read(
        &mut self,
        music: &Music,
        timing: &Timing,
        numbers: &BTreeMap<MeasureId, usize>,
        place: &impl Fn(EventId) -> Place,
    ) -> Result<()> {
        for m in &music.marks {
            if let MarkKind::Point {
                scope: Scope::Staff(staff),
                anchor,
                name,
                args,
            } = &m.kind
            {
                if name == "toClef" {
                    let at = anchor_place(anchor, timing, numbers, place)?;
                    self.changes
                        .entry(*staff)
                        .or_default()
                        .insert(at, args.first().is_some_and(|s| s == "percussion"));
                }
            }
        }
        Ok(())
    }
    pub fn preview(
        score: &NotaScore,
        music: &Music,
        index: &Index,
        loc: &Location,
    ) -> Result<bool> {
        let mut instruments = Self::new(score, music);
        let (staff, initial) = instruments.voices[&loc.voice];
        let changed = music.marks.iter().any(|m| {
            matches!(&m.kind,
           MarkKind::Point {scope:Scope::Staff(s),name,..} if *s==staff && name=="toClef")
        });
        if score.view == View::Single || !changed {
            return Ok(initial);
        }
        let timing = crate::timing(score)?;
        let numbers = music
            .measures
            .iter()
            .enumerate()
            .map(|(i, m)| (m.id, i))
            .collect();
        instruments.read(music, &timing, &numbers, &|id| {
            (
                index.events[&id].measure,
                timing.events[&id].start.unwrap_or_default(),
            )
        })?;
        Ok(instruments.drum(loc, &timing))
    }
}

#[derive(Default)]
pub(super) struct Expression {
    pub tempos: BTreeMap<Place, f64>,
    pub instruments: Instruments,
    pub ties: BTreeMap<NoteId, NoteId>,
    styles: BTreeMap<EventId, Style>,
}

#[derive(Clone, Copy)]
pub(super) struct Style {
    pub shift: i16,
    pub velocity: u8,
    pub gate: f64,
    pub roll: bool,
}

fn shift(name: &str) -> i16 {
    match name {
        "8va" => 12,
        "8vb" => -12,
        "15ma" => 24,
        "15mb" => -24,
        _ => 0,
    }
}
pub(super) fn octave(music: &Music, index: &Index, loc: &Location) -> i16 {
    music
        .marks
        .iter()
        .filter_map(|mark| {
            if let MarkKind::Range {
                name, start, end, ..
            } = &mark.kind
            {
                let a = &index.events[start];
                if a.voice == loc.voice && (a.order..=index.events[end].order).contains(&loc.order)
                {
                    return Some(shift(name));
                }
            }
            None
        })
        .sum()
}

fn dynamic(name: &str) -> Option<i16> {
    Some(match name {
        "pppp" => 20,
        "ppp" => 30,
        "pp" => 42,
        "p" => 54,
        "mp" => 66,
        "mf" => 80,
        "f" => 94,
        "ff" => 106,
        "fff" => 116,
        "ffff" => 126,
        _ => return None,
    })
}

fn tempo(name: &str, args: &[String]) -> Result<Option<f64>> {
    Ok(Some(match name {
        "tempo" => {
            let unit = match args.get(1) {
                Some(v) => v.strip_prefix("unit=").ok_or("速度单位无效")?,
                None => "4",
            };
            let base = unit.trim_end_matches('.');
            let duration = Duration {
                unit: base.parse().map_err(|_| "速度单位无效")?,
                dots: (unit.len() - base.len())
                    .try_into()
                    .map_err(|_| "速度附点无效")?,
            };
            args[0].parse::<f64>().map_err(|_| "速度无效")? * duration.value()?.as_f64() * 4.
        }
        "largo" => 50.,
        "adagio" => 66.,
        "andante" => 80.,
        "moderato" => 104.,
        "allegro" => 132.,
        "presto" => 180.,
        _ => return Ok(None),
    }))
}

impl Expression {
    pub fn bpm(&self, i: usize) -> f64 {
        self.tempos
            .range(..=(i, Fraction::ZERO))
            .next_back()
            .map_or(90., |(_, v)| *v)
    }
    pub fn style(&self, loc: &Location) -> Style {
        self.styles[&loc.event.id]
    }

    pub fn read(
        score: &NotaScore,
        music: &Music,
        index: &Index,
        timing: &Timing,
        bars: &[Written],
        warnings: &mut Vec<String>,
    ) -> Result<Self> {
        let mut expr = Self {
            instruments: Instruments::new(score, music),
            ..Self::default()
        };
        let numbers: BTreeMap<_, _> = music
            .measures
            .iter()
            .enumerate()
            .map(|(i, m)| (m.id, i))
            .collect();
        let mut dynamics: BTreeMap<VoiceId, BTreeMap<Place, i16>> = BTreeMap::new();
        let mut attacks: BTreeMap<EventId, Vec<&str>> = BTreeMap::new();
        let mut resets = Vec::new();
        let mut ramps = Vec::new();
        let mut ignored = BTreeSet::new();
        let place = |id: EventId| {
            (
                index.events[&id].measure,
                timing.events[&id].start.unwrap_or_default(),
            )
        };
        if score.view != View::Single {
            expr.instruments.read(music, timing, &numbers, &place)?;
        }
        for m in &music.marks {
            match &m.kind {
                MarkKind::Tie { from, to } => {
                    expr.ties.insert(*to, *from);
                }
                MarkKind::Point {
                    scope,
                    anchor,
                    name,
                    args,
                } => {
                    let at = anchor_place(anchor, timing, &numbers, &place)?;
                    if let Some(bpm) = tempo(name, args)? {
                        if name == "tempo" {
                            expr.tempos.insert(at, bpm);
                        } else {
                            expr.tempos.entry(at).or_insert(bpm);
                        }
                    } else if name == "tempoI" {
                        resets.push(at);
                    } else if let Some(v) = dynamic(name) {
                        for voice in music.voices() {
                            if matches!(scope, Scope::Global)
                                || *scope == Scope::Voice(voice.id)
                                || *scope == Scope::Staff(voice.staff)
                            {
                                dynamics.entry(voice.id).or_default().insert(at, v);
                            }
                        }
                    } else {
                        if let Anchor::Before(id) = anchor {
                            attacks.entry(*id).or_default().push(name);
                        }
                        if matches!(
                            name.as_str(),
                            "rit"
                                | "rall"
                                | "accel"
                                | "aTempo"
                                | "fermata"
                                | "fermataBelow"
                                | "breath"
                                | "caesura"
                                | "trill"
                                | "mordent"
                                | "invertedMordent"
                                | "turn"
                                | "invertedTurn"
                                | "pedal"
                                | "pedalUp"
                                | "cresc"
                                | "dim"
                                | "decresc"
                        ) {
                            ignored.insert(name);
                        }
                    }
                }
                MarkKind::Range {
                    name, start, end, ..
                } if matches!(name.as_str(), "cresc" | "dim") || shift(name) != 0 => {
                    ramps.push((name, *start, *end));
                }
                MarkKind::Range { name, .. } if matches!(name.as_str(), "pedal" | "glissando") => {
                    ignored.insert(name);
                }
                _ => {}
            }
        }
        for name in ignored {
            warnings.push(format!("!{name} 仅保留记谱，未模拟演奏效果"));
        }
        let first = expr.bpm(0);
        for at in resets {
            expr.tempos.insert(at, first);
        }
        for &id in &index.sequence {
            let loc = &index.events[&id];
            let mut velocity = dynamics
                .get(&loc.voice)
                .and_then(|d| d.range(..=place(id)).next_back())
                .map_or(80, |(_, v)| *v);
            let mut gate = 1.;
            let mut roll = false;
            for &name in attacks.get(&id).into_iter().flatten() {
                match name {
                    "accent" => velocity += 14,
                    "marcato" | "sf" | "sfz" | "fz" | "rfz" | "fp" => velocity += 24,
                    "sffz" => velocity += 36,
                    "staccato" => gate = 0.5,
                    "staccatissimo" => gate = 0.25,
                    "arpeggio" => roll = true,
                    _ => {}
                }
            }
            expr.styles.insert(
                id,
                Style {
                    velocity: velocity.clamp(1, 127) as u8,
                    shift: 0,
                    gate,
                    roll,
                },
            );
        }
        let mut starts = vec![0.];
        for b in bars {
            starts.push(starts.last().unwrap() + b.length);
        }
        let time = |id| {
            let (i, t) = place(id);
            starts[i] + t.as_f64() * 4.
        };
        for (name, start, end) in ramps {
            let a = &index.events[&start];
            let delta = if name == "cresc" { 24. } else { -24. };
            for id in &index.sequence[a.order..=index.events[&end].order] {
                if index.events[id].voice != a.voice {
                    continue;
                }
                let s = expr.styles.get_mut(id).unwrap();
                if shift(name) != 0 {
                    s.shift += shift(name);
                } else {
                    let progress = if start == end {
                        0.5
                    } else {
                        (time(*id) - time(start)) / (time(end) - time(start)).max(1e-9)
                    };
                    s.velocity = (s.velocity as f64 + delta * progress)
                        .round()
                        .clamp(1., 127.) as u8;
                }
            }
        }
        Ok(expr)
    }
}
