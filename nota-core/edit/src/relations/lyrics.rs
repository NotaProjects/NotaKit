use super::*;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct LyricTargets {
    pub writable: Vec<EventId>,
    pub ends: Vec<EventId>,
}

// 续填跳过同段被一字多音覆盖的音。原来已有的歌词仍可单独编辑。
pub fn lyric_targets(m: &Music, event: EventId, verse: u16) -> Result<LyricTargets> {
    targets(m, &m.index()?, event, verse)
}

pub(super) fn targets(m: &Music, idx: &Index, event: EventId, verse: u16) -> Result<LyricTargets> {
    if verse == 0 {
        return Err("歌词段号无效".into());
    }
    let start = idx.event(event)?;
    let spans: BTreeMap<_, _> = m
        .marks
        .iter()
        .filter_map(|k| {
            if let MarkKind::Lyric {
                start,
                end,
                verse: v,
                ..
            } = k.kind
            {
                if v == verse {
                    return Some((start, end));
                }
            }
            None
        })
        .collect();
    let mut writable = vec![];
    let mut ends = vec![];
    let mut until = None;
    let mut extending = false;
    for &id in &idx.sequence {
        let item = &idx.events[&id];
        if item.voice != start.voice || item.grace.is_some() || !item.event.can_anchor_slur() {
            continue;
        }
        let old = spans.get(&id);
        let available = old.is_some() || until.is_none_or(|n| item.order > n);
        if available {
            writable.push(id)
        }
        if old.is_some() {
            extending = false
        }
        if id == event {
            extending = available
        }
        if extending {
            ends.push(id)
        }
        if let Some(Some(end)) = old {
            until = until.max(Some(idx.event(*end)?.order));
        }
    }
    Ok(LyricTargets { writable, ends })
}
