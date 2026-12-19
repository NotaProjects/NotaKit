use super::Notation;
use nota_score::*;
use std::collections::{BTreeMap, BTreeSet};

fn tuplets(nodes: &[Node], parent: Option<u32>, out: &mut BTreeMap<EventId, u32>) {
    for node in nodes {
        match node {
            Node::Tuplet(group) => tuplets(&group.children, Some(group.id.0), out),
            Node::Event(e) => {
                if let Some(group) = parent {
                    out.insert(e.id, group);
                }
            }
            Node::Tremolo(t) => {
                if let Some(group) = parent {
                    for event in &t.events {
                        out.insert(event.id, group);
                    }
                }
            }
        }
    }
}

pub fn assign(
    music: &Music, idx: &Index, time: &Timing, out: &mut Notation,
    bars: &std::ops::Range<usize>,
) -> Result<()> {
    let mut forced = BTreeMap::new();
    for bar in &music.measures[bars.clone()] {
        for nodes in bar.voices.values() {
            tuplets(nodes, None, &mut forced);
        }
    }
    let mut split = BTreeSet::new();
    for mark in &music.marks {
        match &mark.kind {
            MarkKind::Range {
                name, start, end, ..
            } if name == "beam" => {
                let a = idx.event(*start)?;
                let b = idx.event(*end)?;
                for id in &idx.sequence[a.order..=b.order] {
                    if idx.events[id].voice == a.voice {
                        forced.insert(*id, mark.id.0);
                    }
                }
            }
            MarkKind::Point {
                name,
                anchor: Anchor::Before(id),
                ..
            } if name == "breakBeam" => {
                split.insert(*id);
            }
            _ => {}
        }
    }
    let mut meter = &music.meter;
    let mut seq = idx.events_in(bars);
    for (i, bar) in music.measures.iter().take(bars.end).enumerate() {
        if let Some(m) = &bar.meter {
            meter = m;
        }
        if i < bars.start {
            continue;
        }
        let mut ends = vec![];
        let mut end = Fraction::ZERO;
        for beat in meter.beats()? {
            end = end.checked_add(beat)?;
            ends.push(end);
        }
        let len = seq.partition_point(|id| idx.events[id].measure == i);
        let mut prev = None;
        let mut group = 0;
        for id in &seq[..len] {
            let loc = &idx.events[id];
            if loc.grace.is_some() {
                continue;
            }
            let t = time.events.get(id).ok_or("缺少事件的时值")?;
            let beat = t.start.map(|at| {
                let k = ends.partition_point(|v| *v <= at);
                if k < ends.len() {
                    k as u64
                } else {
                    ends.len() as u64
                        + ((at.numerator() as u128 * 4) / at.denominator() as u128) as u64
                }
            });
            let key = (
                loc.voice,
                forced.get(id),
                if forced.contains_key(id) { None } else { beat },
            );
            if prev != Some(key) || split.contains(id) || t.start.is_none() {
                group = id.0;
            }
            out.beams.insert(*id, group);
            prev = Some(key);
        }
        seq = &seq[len..];
    }
    Ok(())
}
