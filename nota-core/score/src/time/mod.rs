//! 书写时值、声部计拍与反复顺序。只在绘制边界转换为浮点数。
mod bars;
mod fraction;
mod groups;
mod lane;
mod meter;
pub mod performance;
mod play;
mod repeats;
mod report;

pub use fraction::Fraction;
pub use groups::{infer_unit, TupletTime};
pub use meter::{Duration, Meter};
pub use play::play_order;
pub use report::{EventTime, TimeIssue, TimeIssueKind, Timing};

use crate::{Anchor, Body, MarkKind, MeasureId, Music, NotaScore, Result, Scope, VoiceId};
use repeats::Repeats;
use std::collections::BTreeSet;

pub fn timing(score: &NotaScore) -> Result<Timing> {
    let mut result = Timing::default();
    let Body::Music(music) = &score.body else {
        return Ok(result);
    };
    let repeats = Repeats::new(music)?;
    let mut spans = bars::BarRepeats::collect(music)?;
    let mut meter = &music.meter;
    let mut meters = Vec::with_capacity(music.measures.len());
    let mut beats = meter.beats()?;
    for (index, measure) in music.measures.iter().enumerate() {
        if let Some(change) = &measure.meter {
            meter = change;
            beats = meter
                .beats()
                .map_err(|e| format!("第 {} 小节，{e}", index + 1))?;
        }
        meters.push(meter);
        result.capacities.insert(measure.id, meter.capacity()?);
        bars::measure_voices(&mut result, music, index, &mut spans, &beats)
            .map_err(|e| format!("第 {} 小节，{e}", index + 1))?;
    }
    for &i in &repeats.unmatched {
        result.issues.push(TimeIssue::at(
            music.measures[i].id,
            TimeIssueKind::UnclosedRepeat,
            "开始反复没有对应的结束反复",
        ));
    }
    repeats.check_passes(music, &mut result);
    play::check_directives(music, &mut result);
    fixed_positions(music, &mut result)?;
    let exemptions = pickups(&result, music, &meters, &repeats)?;
    for (i, measure) in music.measures.iter().enumerate() {
        let Some(target) = result.capacity(measure.id) else {
            continue;
        };
        for &voice in measure.voices.keys() {
            if exemptions.contains(&(measure.id, voice)) {
                continue;
            }
            if let Some(total) = result.total(measure.id, voice) {
                result
                    .check_total(measure.id, voice, None, total, target)
                    .map_err(|e| format!("第 {} 小节，声部 {}，{e}", i + 1, voice.0))?;
            }
        }
    }
    Ok(result)
}

fn pickups(
    result: &Timing,
    music: &Music,
    meters: &[&Meter],
    repeats: &Repeats<'_>,
) -> Result<BTreeSet<(MeasureId, VoiceId)>> {
    let mut exemptions = BTreeSet::new();
    let pairs = repeats
        .ends
        .iter()
        .enumerate()
        .filter_map(|(i, r)| Some((r.as_ref()?.first, i)))
        .chain(std::iter::once((0, music.measures.len())));
    for (first, end) in pairs {
        if end <= first + 1 || !music.measures[first].pickup || meters[first] != meters[end - 1] {
            continue;
        }
        let a = &music.measures[first];
        let b = &music.measures[end - 1];
        let Some(capacity) = result.capacity(a.id) else {
            continue;
        };
        for &voice in a.voices.keys() {
            let (Some(x), Some(y)) = (result.total(a.id, voice), result.total(b.id, voice)) else {
                continue;
            };
            if x > Fraction::ZERO && x < capacity && capacity.checked_sub(x)? == y {
                exemptions.extend([(a.id, voice), (b.id, voice)]);
            }
        }
    }
    Ok(exemptions)
}

fn fixed_positions(music: &Music, result: &mut Timing) -> Result<()> {
    for mark in &music.marks {
        let (measure, position, voice) = match mark.kind {
            MarkKind::Point {
                anchor: Anchor::Fixed(m, t),
                scope,
                ..
            } => (
                m,
                t,
                if let Scope::Voice(v) = scope {
                    Some(v)
                } else {
                    None
                },
            ),
            MarkKind::Navigation {
                anchor: Anchor::Fixed(m, t),
                ..
            } => (m, t, None),
            _ => continue,
        };
        if let Some(capacity) = result.capacity(measure).filter(|&c| c < position) {
            result.issues.push(TimeIssue {
                mark: Some(mark.id),
                voice,
                difference: Some(position.checked_sub(capacity)?),
                ..TimeIssue::at(
                    measure,
                    TimeIssueKind::OutsideMeasure,
                    format!("记号所在的拍位 {position} 超出小节容量 {capacity}"),
                )
            });
        }
    }
    Ok(())
}

/// 在直接父序列中占用的书写时长，包含子组比例，不包含外层比例。
pub fn written_duration(nodes: &[crate::Node]) -> Result<Fraction> {
    groups::scan(nodes, Fraction::ONE, &mut |_| Ok(())).map(|(value, _)| value)
}
