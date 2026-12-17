use super::super::bars::BarRepeats;
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub(super) struct Slot {
    pub event: EventId,
    pub anchor: EventId,
    pub at: f64,
    pub end: f64,
}

pub(super) struct Written<'a> {
    pub key: &'a str,
    pub meter: &'a Meter,
    pub length: f64,
    pub pickup: f64,
    pub slots: Vec<Slot>,
}

fn pairs(nodes: &[Node], strokes: &mut BTreeMap<EventId, (u8, Option<EventId>)>) {
    for node in nodes {
        match node {
            Node::Tremolo(t) => {
                strokes.insert(t.events[0].id, (t.strokes, Some(t.events[1].id)));
                strokes.insert(t.events[1].id, (0, None));
            }
            Node::Tuplet(t) => pairs(&t.children, strokes),
            _ => {}
        }
    }
}

// 倚音从主音两端各借至多四分之一，保持下一事件的精确拍位。
fn write_event(
    slots: &mut Vec<Slot>,
    e: &Event,
    at: f64,
    len: f64,
    strokes: Option<(u8, Option<EventId>)>,
) {
    let mut add = |event, at, end| {
        slots.push(Slot {
            event,
            anchor: event,
            at,
            end,
        })
    };
    let grace = |n: usize| (len * 0.25).min(0.12 * n as f64);
    let start = at + grace(e.before.len());
    let stop = at + len - grace(e.after.len());
    for (group, a, b) in [(&e.before, at, start), (&e.after, stop, at + len)] {
        for (i, g) in group.iter().enumerate() {
            let step = (b - a) / group.len() as f64;
            add(g.id, a + i as f64 * step, a + (i + 1) as f64 * step);
        }
    }
    match strokes {
        Some((0, _)) => {}
        Some((n, other)) => {
            let length = if other.is_some() {
                len * 2.
            } else {
                stop - start
            };
            let count = (length * 2f64.powi(n.min(8) as i32))
                .round()
                .clamp(2., 1024.) as usize;
            let unit = length / count as f64;
            for i in 0..count {
                let id = if i % 2 == 1 {
                    other.unwrap_or(e.id)
                } else {
                    e.id
                };
                add(id, start + i as f64 * unit, start + (i + 1) as f64 * unit);
            }
        }
        None => add(e.id, start, stop),
    }
}

pub(super) fn prepare<'a>(
    music: &'a Music,
    index: &Index,
    timing: &Timing,
    warnings: &mut Vec<String>,
) -> Result<Vec<Written<'a>>> {
    let numbers: BTreeMap<_, _> = music
        .measures
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id, i + 1))
        .collect();
    let mut invalid = BTreeSet::new();
    for issue in &timing.issues {
        use TimeIssueKind::*;
        warnings.push(format!(
            "第 {} 小节，{}",
            numbers[&issue.measure], issue.message
        ));
        if matches!(
            issue.kind,
            UnknownLength | MissingSource | MismatchedRepeat | OffBeat
        ) {
            if let Some(id) = issue.event {
                invalid.insert(id);
            }
        }
    }
    let repeats = BarRepeats::collect(music)?;
    let mut strokes = BTreeMap::new();
    for mark in &music.marks {
        if let MarkKind::Point {
            name,
            anchor: Anchor::Before(id),
            args,
            ..
        } = &mark.kind
        {
            if name == "tremolo" {
                strokes.insert(
                    *id,
                    (args.first().and_then(|s| s.parse().ok()).unwrap_or(3), None),
                );
            }
        }
    }
    let mut bars: Vec<Written> = Vec::new();
    let mut meter = &music.meter;
    let mut key = music.key.as_str();
    let mut events = index.sequence.iter().map(|id| &index.events[id]).peekable();
    let mut total = 0;
    for (i, m) in music.measures.iter().enumerate() {
        if let Some(v) = &m.meter {
            meter = v;
        }
        if let Some(v) = &m.key {
            key = v;
        }
        for nodes in m.voices.values() {
            pairs(nodes, &mut strokes);
        }
        let capacity = timing.capacity(m.id).map_or(0., |t| t.as_f64() * 4.);
        let length = m
            .voices
            .keys()
            .filter_map(|v| timing.total(m.id, *v))
            .filter(|v| *v > Fraction::ZERO)
            .max()
            .map_or(capacity, |v| v.as_f64() * 4.);
        if length == 0. {
            warnings.push(format!("第 {} 小节没有可确定的时长，已跳过", i + 1));
        }
        let pickup = if m.pickup {
            (capacity - length).max(0.)
        } else {
            0.
        };
        let mut slots = Vec::new();
        while let Some(loc) = events.next_if(|l| l.measure == i) {
            let e = loc.event;
            if loc.grace.is_some() {
                continue;
            }
            let t = timing.events[&e.id];
            let (Some(at), Some(len)) = (t.start, t.length) else {
                if !invalid.contains(&e.id) {
                    return Err(format!("第 {} 小节拍位未定，无法演奏", i + 1));
                }
                continue;
            };
            let (at, len) = (at.as_f64() * 4., len.as_f64() * 4.);
            if matches!(e.kind, EventKind::RepeatBar | EventKind::RepeatBeat)
                && !invalid.contains(&e.id)
            {
                let distance = if e.kind == EventKind::RepeatBar {
                    repeats.distance(m.id, loc.voice)
                } else {
                    1
                };
                let (source, from) = if at > 0. {
                    (&slots, at - len)
                } else if let Some(prev) = i.checked_sub(distance).and_then(|p| bars.get(p)) {
                    (
                        &prev.slots,
                        if e.kind == EventKind::RepeatBeat {
                            prev.length - len
                        } else {
                            0.
                        },
                    )
                } else {
                    return Err("重复缺少来源".into());
                };
                let mut copied = Vec::new();
                for s in source {
                    if index.events[&s.event].voice != loc.voice
                        || s.end <= from + 1e-9
                        || s.at >= from + len - 1e-9
                    {
                        continue;
                    }
                    if s.at < from - 1e-9 || s.end > from + len + 1e-9 {
                        warnings.push(format!("第 {} 小节重复跨越音符边界，按拍组截取", i + 1));
                    }
                    copied.push(Slot {
                        event: s.event,
                        anchor: e.id,
                        at: at + (s.at - from).max(0.),
                        end: at + (s.end - from).min(len),
                    });
                }
                slots.extend(copied);
            } else {
                write_event(&mut slots, e, at, len, strokes.get(&e.id).copied());
            }
            if total + slots.len() > 500_000 {
                return Err("乐谱展开过长，请分段播放".into());
            }
        }
        total += slots.len();
        slots.sort_by(|a, b| a.at.total_cmp(&b.at));
        bars.push(Written {
            key,
            meter,
            length,
            pickup,
            slots,
        });
    }
    Ok(bars)
}
