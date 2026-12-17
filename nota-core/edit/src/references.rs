use crate::session::Transaction;
use nota_score::*;
use std::collections::{BTreeMap, BTreeSet};

impl Transaction {
    /// 仅修复原本合法且受本次改动影响的引用。新增或改写的记号交由模型直接检查。
    pub(crate) fn relink(&mut self, previous: &NotaScore) -> Result<()> {
        let (Body::Music(before), Body::Music(after)) =
            (&previous.body, &mut self.state.score.body)
        else {
            return Ok(());
        };
        if after.marks.is_empty() {
            return Ok(());
        }
        let old = before.index()?;
        let previous_marks: BTreeMap<_, _> = before.marks.iter().map(|m| (m.id, m)).collect();
        let marks = std::mem::take(&mut after.marks);
        let current = after.index()?;
        let mut times = None;
        let mut retained = Vec::with_capacity(marks.len());
        for mut mark in marks {
            if previous_marks.get(&mark.id).copied() != Some(&mark) {
                retained.push(mark);
                continue;
            }
            let keep = match &mut mark.kind {
                MarkKind::Tie { from, to } => {
                    let valid = current.valid_tie(*from, *to);
                    if !valid {
                        self.warnings
                            .push(format!("延音线 {} 的端点失效，已解除", mark.id.0));
                    }
                    valid
                }
                MarkKind::Finger { note, .. } => current.notes.contains_key(note),
                MarkKind::Point {
                    scope,
                    anchor,
                    name,
                    ..
                } => {
                    let scoped = match scope {
                        Scope::Global => true,
                        Scope::Staff(staff) => after.staves().any(|s| s.id == *staff),
                        Scope::Voice(voice) => after.voices().any(|v| v.id == *voice),
                    };
                    match *anchor {
                        Anchor::Before(id) | Anchor::After(id)
                            if scoped && !current.events.contains_key(&id) =>
                        {
                            let original = old.event(id)?;
                            if (*scope == Scope::Global
                                || matches!(name.as_str(), "toClef" | "text"))
                                && after
                                    .measures
                                    .iter()
                                    .any(|m| m.id == before.measures[original.measure].id)
                            {
                                if times.is_none() {
                                    times = Some(timing(previous)?);
                                }
                                let at = times
                                    .as_ref()
                                    .unwrap()
                                    .events
                                    .get(&id)
                                    .ok_or("记号原位置未定")?;
                                *anchor = Anchor::Fixed(
                                    at.measure,
                                    at.start.ok_or("请先移除或移动拍位未定的记号")?,
                                );
                                true
                            } else {
                                false
                            }
                        }
                        _ => scoped && anchor_exists(after, *anchor),
                    }
                }
                MarkKind::Navigation { anchor, .. } => anchor_exists(after, *anchor),
                MarkKind::Range {
                    start, end, name, ..
                } => {
                    let mut candidates = surviving(&old, &current, *start, *end)?.filter(|id| {
                        let p = &current.events[id];
                        let pitched = !p.event.notes().is_empty();
                        match name.as_str() {
                            "slur" => p.event.can_anchor_slur(),
                            "phrase" => p.event.can_anchor_slur() && p.grace.is_none(),
                            "glissando" => pitched,
                            "beam" => {
                                (pitched || p.event.kind == EventKind::Rhythm)
                                    && p.event.duration.is_some_and(|d| d.unit >= 8)
                                    && p.grace == old.events[start].grace
                            }
                            "circle" | "bracket" => true,
                            _ => p.grace.is_none(),
                        }
                    });
                    let Some(first) = candidates.next() else {
                        continue;
                    };
                    let last = candidates.next_back().unwrap_or(first);
                    *start = first;
                    *end = last;
                    first != last
                        || !matches!(name.as_str(), "slur" | "glissando" | "phrase" | "beam")
                }
                MarkKind::Lyric { start, end, .. } => {
                    let accepts = |id: &EventId| {
                        current.events.get(id).is_some_and(|p| {
                            p.grace.is_none()
                                && matches!(p.event.kind, EventKind::Chord(_) | EventKind::Rhythm)
                        })
                    };
                    if let Some(e) = *end {
                        let voice = current.events.get(start).map(|p| p.voice);
                        let valid_end = |id: &EventId| {
                            current
                                .events
                                .get(id)
                                .is_some_and(|p| Some(p.voice) == voice && p.grace.is_none())
                        };
                        if !valid_end(&e) {
                            *end = surviving(&old, &current, *start, e)?
                                .rfind(|id| id != start && valid_end(id));
                        }
                    }
                    accepts(start)
                }
                MarkKind::Ending { start, end, .. } => start != end,
            };
            if keep {
                retained.push(mark);
            }
        }
        after.marks = retained;
        Ok(())
    }
}

fn surviving<'a>(
    old: &'a Index<'_>,
    current: &'a Index<'_>,
    start: EventId,
    end: EventId,
) -> Result<impl DoubleEndedIterator<Item = EventId> + 'a> {
    let from = old.event(start)?;
    let to = old.event(end)?;
    let voice = match (current.events.get(&start), current.events.get(&end)) {
        (Some(a), Some(b)) if a.voice == b.voice => a.voice,
        _ => from.voice,
    };
    Ok(old.sequence[from.order..=to.order]
        .iter()
        .copied()
        .filter(move |id| current.events.get(id).is_some_and(|p| p.voice == voice)))
}

fn anchor_exists(music: &Music, anchor: Anchor) -> bool {
    match anchor {
        Anchor::Fixed(id, _) | Anchor::Start(id) | Anchor::End(id) => {
            music.measures.iter().any(|m| m.id == id)
        }
        _ => true,
    }
}

pub(crate) fn remove_marks(music: &mut Music, ids: &BTreeSet<MarkId>, cascade: bool) -> Result<()> {
    let mut affected = Vec::new();
    for mark in &music.marks {
        if let MarkKind::Navigation { target, coda, .. } = mark.kind {
            if !ids.contains(&mark.id)
                && [target, coda]
                    .into_iter()
                    .flatten()
                    .any(|id| ids.contains(&id))
            {
                affected.push(mark.id);
            }
        }
    }
    if !cascade && !affected.is_empty() {
        return Err(format!("以下跳转引用该目标，请一并删除或取消 {affected:?}"));
    }
    music
        .marks
        .retain(|m| !ids.contains(&m.id) && !affected.contains(&m.id));
    Ok(())
}
