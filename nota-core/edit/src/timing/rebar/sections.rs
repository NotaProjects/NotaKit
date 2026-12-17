use crate::locate::measure_index;
use nota_score::*;
use std::{collections::BTreeSet, ops::Range};

/// 有音乐意义的边界不能被平移。普通单线和原来的缺拍都不占时。
pub(super) fn sections(m: &Music, first: usize, times: &Timing) -> Result<Vec<Range<usize>>> {
    let end = (first + 1..m.measures.len())
        .find(|&i| m.measures[i].meter.is_some())
        .unwrap_or(m.measures.len());
    let mut before = BTreeSet::new();
    let mut after = BTreeSet::new();
    let mut locked = BTreeSet::new();
    for mark in &m.marks {
        match mark.kind {
            MarkKind::Point { anchor, .. } | MarkKind::Navigation { anchor, .. } => match anchor {
                Anchor::Start(id) | Anchor::Fixed(id, _) => {
                    before.insert(id);
                }
                Anchor::End(id) => {
                    after.insert(id);
                }
                _ => {}
            },
            MarkKind::Ending { start, end, .. } => locked.extend([start, end]),
            _ => {}
        }
    }

    // 小节重复引用前面的实际小节，不能通过改变小节数悄悄换掉来源。
    let mut keep = BTreeSet::new();
    for group in &m.groups {
        if group.kind == BarGroupKind::RepeatBars {
            let a = measure_index(m, group.start)?;
            let b = measure_index(m, group.end)?;
            keep.extend(a.saturating_sub(b + 1 - a)..a);
        }
    }
    for (i, bar) in m.measures.iter().enumerate() {
        if bar
            .voices
            .values()
            .any(|seq| matches!(seq.as_slice(),[Node::Event(e)] if e.kind == EventKind::RepeatBar))
        {
            if i > 0 {
                keep.insert(i - 1);
            }
        }
    }
    let mut ranges = Vec::new();
    let mut start = first;
    for i in first..end {
        let bar = &m.measures[i];
        let boundary = &m.boundaries[i];
        let fixed = keep.contains(&i)
            || bar.pickup
            || bar.voices.values().any(|seq| {
                seq.is_empty()
                    || seq
                        .iter()
                        .any(|n| matches!(n,Node::Event(e) if e.duration.is_none()))
            });
        if start < i
            && (fixed
                || before.contains(&bar.id)
                || bar.key.is_some()
                || bar.number.is_some()
                || locked.contains(&boundary.id)
                || boundary.flow != Flow::Auto
                || !matches!(boundary.line, Barline::Single | Barline::Omitted)
                || !m.measures[i - 1].voices.keys().eq(bar.voices.keys()))
        {
            ranges.push(start..i);
            start = i;
        }
        if fixed {
            start = i + 1;
            continue;
        }
        // 声部实际长度不一致时，下一小节仍从同一个拍位一起起奏。
        let mut lengths = bar.voices.keys().map(|&voice| times.total(bar.id, voice));
        let length = lengths.next();
        if after.contains(&bar.id) || lengths.any(|l| Some(l) != length) {
            ranges.push(start..i + 1);
            start = i + 1;
        }
    }
    if start < end {
        ranges.push(start..end);
    }
    Ok(ranges)
}
