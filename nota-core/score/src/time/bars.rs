use super::{lane::Lane, TimeIssue, TimeIssueKind::*, Timing};
use crate::{BarGroupKind, Event, EventKind, Fraction, MeasureId, Music, Node, Result, VoiceId};
use std::collections::BTreeMap;

pub(super) struct BarRepeats {
    offsets: BTreeMap<(MeasureId, VoiceId), usize>,
    // 这里保存可展开的实际来源时长。无来源和容量被强制为整小节是两件事。
    sources: BTreeMap<(MeasureId, VoiceId), Option<Fraction>>,
    last_beats: BTreeMap<(MeasureId, VoiceId), Fraction>,
}

impl BarRepeats {
    pub fn collect(music: &Music) -> Result<Self> {
        let index: BTreeMap<_, _> = music
            .measures
            .iter()
            .enumerate()
            .map(|(i, m)| (m.id, i))
            .collect();
        let mut offsets = BTreeMap::new();
        for group in &music.groups {
            if group.kind != BarGroupKind::RepeatBars {
                continue;
            }
            let start = *index.get(&group.start).ok_or("重复组缺少起点")?;
            let end = *index.get(&group.end).ok_or("重复组缺少终点")?;
            let measures = music.measures.get(start..=end).ok_or("重复组范围无效")?;
            for bar in measures {
                if offsets
                    .insert((bar.id, group.voice), measures.len())
                    .is_some()
                {
                    return Err("同一声部的小节重复不能重叠".into());
                }
            }
        }
        Ok(Self {
            offsets,
            sources: BTreeMap::new(),
            last_beats: BTreeMap::new(),
        })
    }

    pub(super) fn distance(&self, measure: MeasureId, voice: VoiceId) -> usize {
        self.offsets.get(&(measure, voice)).copied().unwrap_or(1)
    }

    fn source(
        &mut self,
        result: &Timing,
        music: &Music,
        index: usize,
        lane: Lane,
    ) -> Option<Fraction> {
        let target = (lane.measure, lane.voice);
        let distance = self.distance(lane.measure, lane.voice);
        let value = index.checked_sub(distance).and_then(|i| {
            let id = music.measures[i].id;
            self.sources
                .get(&(id, lane.voice))
                .copied()
                .unwrap_or_else(|| result.total(id, lane.voice).filter(|&v| v > Fraction::ZERO))
        });
        self.sources.insert(target, value);
        value
    }
}

struct WholeBar<'a> {
    lane: Lane,
    event: &'a Event,
    source: Option<Fraction>,
}

impl WholeBar<'_> {
    fn resolve(self, result: &mut Timing, aligned: Option<Fraction>, conflict: bool) -> Result<()> {
        let Self {
            lane,
            event,
            source,
        } = self;
        let capacity = result.capacity(lane.measure);
        let length = capacity.or(source).or(aligned);
        let mut warn = |kind, message| {
            result
                .issues
                .push(TimeIssue::at(lane.measure, kind, message).event(lane.voice, event.id));
        };
        if event.kind == EventKind::RepeatBar {
            match source {
                None => warn(MissingSource, "重复小节的来源缺失、为空或时长未定"),
                Some(t) if capacity.is_some_and(|v| v != t) || conflict => {
                    warn(MismatchedRepeat, "来源小节与目标小节长度不一致")
                }
                _ => {}
            }
        }
        if length.is_none() {
            warn(UnknownLength, "无法确定整小节时长");
        }
        lane.record(result, event, Some(Fraction::ZERO), length)?;
        result
            .totals
            .entry(lane.measure)
            .or_default()
            .insert(lane.voice, length);
        Ok(())
    }
}

pub(super) fn measure_voices(
    result: &mut Timing,
    music: &Music,
    index: usize,
    repeats: &mut BarRepeats,
    beats: &[Fraction],
) -> Result<()> {
    let measure = &music.measures[index];
    let previous = index.checked_sub(1).map(|i| music.measures[i].id);
    let mut pending = Vec::new();
    let mut aligned = None;
    let mut conflict = false;
    for (&voice, nodes) in &measure.voices {
        let lane = Lane {
            measure: measure.id,
            voice,
        };
        let length = match nodes.as_slice() {
            [Node::Event(event)]
                if matches!(
                    event.kind,
                    EventKind::BarRest | EventKind::BlankBar | EventKind::RepeatBar
                ) =>
            {
                let source = if event.kind == EventKind::RepeatBar {
                    repeats.source(result, music, index, lane)
                } else {
                    None
                };
                if let Some(&beat) = beats.last() {
                    if event.kind != EventKind::RepeatBar || source.is_some() {
                        repeats.last_beats.insert((measure.id, voice), beat);
                    }
                }
                pending.push(WholeBar {
                    lane,
                    event,
                    source,
                });
                result.capacity(measure.id).or(source)
            }
            _ => {
                let source = previous.and_then(|id| repeats.last_beats.get(&(id, voice)).copied());
                let (total, last_beat) = lane
                    .sequence(result, nodes, beats, source)
                    .map_err(|e| format!("声部 {}，{e}", voice.0))?;
                if let (Some(t), Some(c), Some(beat)) =
                    (total, result.capacity(measure.id), last_beat)
                {
                    if t >= c {
                        repeats.last_beats.insert((measure.id, voice), beat);
                    }
                }
                result
                    .totals
                    .entry(measure.id)
                    .or_default()
                    .insert(voice, total);
                total
            }
        };
        if let Some(value) = length.filter(|&t| t > Fraction::ZERO) {
            conflict |= aligned.is_some_and(|t| t != value);
            aligned = Some(value);
        }
    }
    // 无固定拍号时，先收齐所有独立时长再对齐，避免后写的声部借到前面已推算的值。
    for bar in pending {
        bar.resolve(
            result,
            aligned.filter(|_| !conflict),
            conflict && beats.is_empty(),
        )?;
    }
    Ok(())
}
