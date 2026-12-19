//! 演奏按书写拍位展开。沿用 Dolce timeline.rs 的同刻锚点、相邻延音和弱起拍点规则。
//! beat 是四分音符数，start、end、time 和 duration 是原速秒数。
mod expression;
mod written;

use super::play;
use crate::*;
use expression::Expression;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Default)]
pub struct Timeline {
    pub voices: Vec<Track>,
    pub bars: Vec<Bar>,
    pub notes: Vec<Sound>,
    pub anchors: Vec<Position>,
    pub clicks: Vec<Click>,
    pub tempos: Vec<Tempo>,
    pub duration: f64,
    pub beats: f64,
    pub warnings: Vec<String>,
}
#[derive(Serialize)]
pub struct Track {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instrument: Option<String>,
    pub id: VoiceId,
    pub part: PartId,
    pub name: String,
}
#[derive(Serialize)]
pub struct Bar {
    pub measure: MeasureId,
    pub bar: usize,
    pub occurrence: usize,
    pub beat: f64,
    pub start: f64,
    pub end: f64,
    pub meter: Option<[u32; 2]>,
    /// 各拍组占用的四分音符数，预备拍需要弱起和不完整小节的完整拍型。
    pub pulses: Vec<f64>,
    pub fifths: i8,
    pub minor: bool,
}
#[derive(Serialize)]
pub struct Position {
    pub bar: usize,
    pub measure: MeasureId,
    pub occurrence: usize,
    pub events: Vec<EventId>,
    pub time: f64,
    pub beat: f64,
}
#[derive(Serialize)]
pub struct Tempo {
    pub beat: f64,
    pub bpm: f64,
    pub time: f64,
}
#[derive(Serialize)]
pub struct Click {
    pub time: f64,
    pub down: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sound {
    pub voice: VoiceId,
    pub event: EventId,
    pub note: Option<NoteId>,
    pub pitch: u8,
    pub percussion: bool,
    pub velocity: u8,
    pub start: f64,
    pub end: f64,
    pub beat: f64,
    pub end_beat: f64,
}
#[derive(Serialize)]
pub struct Tone {
    pub note: Option<NoteId>,
    pub pitch: u8,
    pub percussion: bool,
}

fn tones(event: &Event, drum: bool, shift: i16) -> Result<Vec<Tone>> {
    if event.kind == EventKind::Rhythm || (drum && !event.notes().is_empty()) {
        return Ok(vec![Tone {
            note: None,
            pitch: 76,
            percussion: true,
        }]);
    }
    event
        .notes()
        .iter()
        .map(|n| {
            let p = n.pitch;
            let step = "C D EF G A B".find(p.step).ok_or("无法识别音高")?;
            let midi = 12 * (p.octave as i16 + 1) + step as i16 + p.alter as i16 + shift;
            if !(0..=127).contains(&midi) {
                return Err(format!("音符 {} 超出 MIDI 音域", n.id.0));
            }
            Ok(Tone {
                note: Some(n.id),
                pitch: midi as u8,
                percussion: false,
            })
        })
        .collect()
}

pub fn audition(
    score: &NotaScore,
    event: EventId,
    change: Option<(NoteId, Pitch)>,
) -> Result<Vec<Tone>> {
    let music = score.music()?;
    let index = music.index()?;
    let loc = index.event(event)?;
    let shift = expression::octave(music, &index, loc);
    let drum = expression::Instruments::preview(score, music, &index, loc)?;
    let Some((id, pitch)) = change else {
        return tones(loc.event, drum, shift);
    };
    // 拖动时只替换正在试听的和弦音，不为发声复制或重新计拍整谱。
    let mut chord = loc.event.clone();
    let EventKind::Chord(notes) = &mut chord.kind else {
        return Ok(vec![]);
    };
    notes
        .iter_mut()
        .find(|n| n.id == id)
        .ok_or("和弦中找不到拖动的音")?
        .pitch = pitch;
    tones(&chord, drum, shift)
}

fn seconds(tempos: &[Tempo], beat: f64) -> f64 {
    let i = tempos.partition_point(|t| t.beat <= beat);
    if i == 0 {
        return beat * 60. / 90.;
    }
    let t = &tempos[i - 1];
    t.time + (beat - t.beat) * 60. / t.bpm
}

impl Timeline {
    fn tempo(&mut self, beat: f64, bpm: f64) {
        if self.tempos.last().is_some_and(|t| t.beat == beat) {
            self.tempos.pop();
        }
        if self.tempos.last().is_some_and(|t| t.bpm == bpm) {
            return;
        }
        let time = seconds(&self.tempos, beat);
        self.tempos.push(Tempo { beat, bpm, time });
    }
}

pub fn build(score: &NotaScore) -> Result<Timeline> {
    let timing = score.validated_timing()?;
    let music = score.music()?;
    let index = music.index()?;
    let mut out = Timeline::default();
    for part in &music.parts {
        for v in &part.voices {
            let name = if !v.name.is_empty() {
                &v.name
            } else {
                &part.name
            };
            out.voices.push(Track {
                instrument: v.instrument.clone().or_else(|| part.instrument.clone()),
                id: v.id,
                part: part.id,
                name: name.clone(),
            });
        }
    }
    let bars = written::prepare(music, &index, &timing, &mut out.warnings)?;
    let expr = Expression::read(score, music, &index, &timing, &bars, &mut out.warnings)?;
    let mut counts = vec![0; bars.len()];
    // 按单音 ID 接续。和弦中两个同音可以只延续其中一个。
    let mut held: BTreeMap<NoteId, (usize, f64)> = BTreeMap::new();
    for visit in play::visits(score)? {
        let i = visit.index;
        let data = &bars[i];
        let measure = music.measures[i].id;
        counts[i] += 1;
        let occurrence = counts[i];
        let len = visit
            .until
            .map_or(data.length, |t| data.length.min(t.as_f64() * 4.));
        let base = out.beats;
        let end = base + len;
        // 回跳恢复落点的速度，向前跳过未选中的房号时不带走其中的速度变化。
        if out.bars.last().is_none_or(|b| b.bar > i) {
            out.tempo(base, expr.bpm(i));
        }
        for (&(_, at), &bpm) in expr
            .tempos
            .range((i, Fraction::ZERO)..(i + 1, Fraction::ZERO))
        {
            let t = at.as_f64() * 4.;
            if t < len || (visit.until.is_none() && t == len) {
                out.tempo(base + t, bpm);
            }
        }
        let sec = |beat| seconds(&out.tempos, beat);
        let meter = match data.meter {
            Meter::Fixed { groups, unit } => Some([Meter::numerator(groups)?, u32::from(*unit)]),
            _ => None,
        };
        let pulses: Vec<_> = data
            .meter
            .beats()?
            .iter()
            .map(|b| b.as_f64() * 4.)
            .collect();
        let mut click = -data.pickup;
        for &pulse in &pulses {
            if click >= len - 1e-9 {
                break;
            }
            if click >= -1e-9 {
                out.clicks.push(Click {
                    time: sec(base + click.max(0.)),
                    down: click.abs() < 1e-9 && data.pickup == 0.,
                });
            }
            click += pulse;
        }
        out.bars.push(Bar {
            measure,
            bar: i + 1,
            occurrence,
            beat: base,
            start: sec(base),
            end: sec(end),
            meter,
            pulses,
            fifths: fifths(data.key)?,
            minor: data.key.ends_with('m'),
        });
        if len > 0. {
            out.anchors.push(Position {
                bar: i + 1,
                measure,
                occurrence,
                events: vec![],
                time: sec(base),
                beat: base,
            });
        }
        for slot in &data.slots {
            if slot.at >= len {
                break;
            }
            let beat = base + slot.at;
            let until = end.min(base + slot.end);
            if until <= beat {
                continue;
            }
            if out
                .anchors
                .last()
                .is_none_or(|a| (a.beat - beat).abs() > 1e-9)
            {
                out.anchors.push(Position {
                    bar: i + 1,
                    measure,
                    occurrence,
                    events: vec![],
                    time: sec(beat),
                    beat,
                });
            }
            let anchor = out.anchors.last_mut().unwrap();
            if !anchor.events.contains(&slot.anchor) {
                anchor.events.push(slot.anchor);
            }
            let loc = &index.events[&slot.event];
            let voice = loc.voice;
            let style = expr.style(loc);
            // 倚音借走主音的首尾，延音的相邻性仍按书写拍位判断。
            let mut joined_at = beat;
            let mut joined_until = until;
            if slot.anchor == slot.event
                && (!loc.event.before.is_empty() || !loc.event.after.is_empty())
            {
                let t = timing.events[&slot.event];
                if let (Some(at), Some(length)) = (t.start, t.length) {
                    joined_at = base + at.as_f64() * 4.;
                    joined_until = end.min(joined_at + length.as_f64() * 4.);
                }
            }
            let chord = tones(loc.event, expr.instruments.drum(loc, &timing), style.shift)?;
            for (k, tone) in chord.into_iter().enumerate() {
                let onset = if style.roll {
                    beat + (0.06 * k as f64).min((until - beat) * 0.45)
                } else {
                    beat
                };
                let release = onset + (until - onset) * style.gate;
                let previous = tone
                    .note
                    .and_then(|id| expr.ties.get(&id))
                    .and_then(|from| held.get(from))
                    .filter(|(n, t)| {
                        (t - joined_at).abs() < 1e-8 && out.notes[*n].pitch == tone.pitch
                    });
                let n = if let Some(&(n, _)) = previous {
                    out.notes[n].end_beat = release;
                    out.notes[n].end = sec(release);
                    n
                } else {
                    out.notes.push(Sound {
                        voice,
                        event: slot.anchor,
                        note: tone.note,
                        pitch: tone.pitch,
                        percussion: tone.percussion,
                        velocity: style.velocity,
                        start: sec(onset),
                        end: sec(release),
                        beat: onset,
                        end_beat: release,
                    });
                    out.notes.len() - 1
                };
                if let Some(id) = tone.note {
                    held.insert(id, (n, joined_until));
                }
            }
        }
        out.beats = end;
        if out.notes.len() + out.anchors.len() + out.clicks.len() > 1_000_000 {
            return Err("演奏展开超过一百万个事件，请缩短反复或分段播放".into());
        }
    }
    out.notes.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    out.duration = seconds(&out.tempos, out.beats);
    Ok(out)
}
