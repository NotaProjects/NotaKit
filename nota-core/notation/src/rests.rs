use nota_score::*;
use std::collections::{BTreeMap, BTreeSet};

// 仅在所有可见谱表都能合并时压缩。保留原始小节与每一条分界。
pub fn runs(m: &Music, index: &Index) -> Result<BTreeMap<MeasureId, usize>> {
    let mut coverage = vec![BTreeSet::new(); m.measures.len()];
    let mut runs = BTreeMap::new();
    if !m.groups.iter().any(|g| g.kind == BarGroupKind::MultiRest) {
        return Ok(runs);
    }
    let positions: BTreeMap<_, _> = m
        .measures
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id, i))
        .collect();
    for g in m
        .groups
        .iter()
        .filter(|g| g.kind == BarGroupKind::MultiRest)
    {
        let a = *positions.get(&g.start).ok_or("多小节休止起点缺失")?;
        let b = *positions.get(&g.end).ok_or("多小节休止终点缺失")?;
        for set in &mut coverage[a..=b] {
            set.insert(g.id);
        }
    }
    let mut busy = BTreeSet::new();
    let mut edges = BTreeSet::new();
    for mark in &m.marks {
        match mark.kind {
            MarkKind::Ending { start, end, .. } => {
                edges.extend([start, end]);
            }
            MarkKind::Navigation { anchor, .. } | MarkKind::Point { anchor, .. } => {
                busy.insert(match anchor {
                    Anchor::Before(id) | Anchor::After(id) => index.event(id)?.measure,
                    Anchor::Start(id) | Anchor::Fixed(id, _) | Anchor::End(id) => positions[&id],
                });
            }
            MarkKind::Lyric { start, end, .. } => {
                busy.insert(index.event(start)?.measure);
                if let Some(e) = end {
                    busy.insert(index.event(e)?.measure);
                }
            }
            MarkKind::Range { start, end, .. } => {
                busy.extend([index.event(start)?.measure, index.event(end)?.measure]);
            }
            _ => {}
        }
    }
    let plain = |i: usize| {
        !coverage[i].is_empty() && !busy.contains(&i)
        && m.measures[i].voices.values().all(|nodes| matches!(nodes.as_slice(),[Node::Event(e)] if e.kind==EventKind::BarRest && !e.hidden))
    };
    let mut i = 0;
    while i < coverage.len() {
        if !plain(i) {
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end < coverage.len() && coverage[i] == coverage[end] && plain(end) {
            let edge = &m.boundaries[end];
            let bar = &m.measures[end];
            if bar.number.is_some() || !matches!(edge.line, Barline::Omitted | Barline::Single)
                || edge.flow != Flow::Auto
                || edges.contains(&edge.id)
                || bar.key.is_some()
                || bar.meter.is_some()
                || bar.number.is_some()
                || bar.pickup
            {
                break;
            }
            end += 1;
        }
        if end > i + 1 {
            runs.insert(m.measures[i].id, end - i);
        }
        i = end;
    }
    Ok(runs)
}
