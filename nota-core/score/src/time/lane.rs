use super::{
    groups::{scan, Tick},
    EventTime, TimeIssue,
    TimeIssueKind::*,
    Timing,
};
use crate::{Event, EventKind, Fraction, MeasureId, Node, Result, VoiceId};

#[derive(Clone, Copy)]
pub(super) struct Lane {
    pub measure: MeasureId,
    pub voice: VoiceId,
}

impl Lane {
    pub fn record(
        self,
        result: &mut Timing,
        event: &Event,
        start: Option<Fraction>,
        length: Option<Fraction>,
    ) -> Result<Option<Fraction>> {
        let end = match (start, length) {
            (Some(start), Some(value)) => Some(start.checked_add(value)?),
            _ => None,
        };
        let timing = EventTime {
            measure: self.measure,
            voice: self.voice,
            start,
            length,
        };
        result.events.insert(event.id, timing);
        for (graces, start) in [(&event.before, start), (&event.after, end)] {
            for grace in graces {
                result.events.insert(
                    grace.id,
                    EventTime {
                        start,
                        length: Some(Fraction::ZERO),
                        ..timing
                    },
                );
            }
        }
        Ok(end)
    }

    pub fn sequence(
        self,
        result: &mut Timing,
        nodes: &[Node],
        beats: &[Fraction],
        mut source: Option<Fraction>,
    ) -> Result<(Option<Fraction>, Option<Fraction>)> {
        let mut start = Some(Fraction::ZERO);
        let mut adjacent = false;
        for node in nodes {
            if let Node::Event(event) = node {
                if event.kind == EventKind::RepeatBeat {
                    let value =
                        self.repeat_beat(result, event, start, beats, &mut source, adjacent)?;
                    adjacent = true;
                    start = self.record(result, event, start, value)?;
                    continue;
                }
            }
            adjacent = false;
            scan(std::slice::from_ref(node), Fraction::ONE, &mut |tick| {
                match tick {
                    Tick::Event(event, value) => {
                        start = self.record(result, event, start, Some(value))?;
                    }
                    Tick::Tuplet(id, t) => {
                        result.tuplets.insert(id, t);
                        result.check_total(
                            self.measure,
                            self.voice,
                            Some(id),
                            t.written,
                            t.target,
                        )?;
                    }
                }
                Ok(())
            })?;
        }
        let last = if adjacent {
            source
        } else {
            beats.last().copied()
        };
        Ok((start, last))
    }

    fn repeat_beat(
        self,
        result: &mut Timing,
        event: &Event,
        start: Option<Fraction>,
        beats: &[Fraction],
        source: &mut Option<Fraction>,
        adjacent: bool,
    ) -> Result<Option<Fraction>> {
        let mut warn = |kind, message| {
            result
                .issues
                .push(TimeIssue::at(self.measure, kind, message).event(self.voice, event.id));
        };
        if let Some(start) = start {
            let mut boundary = Fraction::ZERO;
            for &beat in beats {
                let next = boundary.checked_add(beat)?;
                if start < next {
                    if start != boundary {
                        warn(OffBeat, "拍重复未对齐拍组起点");
                    }
                    match *source {
                        None => warn(MissingSource, "拍重复找不到完整的前一拍组"),
                        Some(len) if len != beat => {
                            warn(MismatchedRepeat, "前一拍组与当前拍组长度不同")
                        }
                        _ => {}
                    }
                    return Ok(Some(beat));
                }
                // 连续拍重复沿用原始拍组。缺来源的重复即使占满一拍，也不能成为后续重复的来源。
                if !adjacent {
                    *source = Some(beat);
                }
                boundary = next;
            }
        }
        warn(UnknownLength, "无法确定拍重复所在的拍组");
        Ok(None)
    }
}
