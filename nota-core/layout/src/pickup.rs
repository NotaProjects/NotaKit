//! 弱起换行只生成本次排版的显示片段，编辑器和演奏时间轴始终读取原谱。
use nota_scene::scene::{IdentityKind, Node as SceneNode, Page};
use nota_score::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Fragments {
    pub source: Vec<usize>,
    // 右片段中的持续音指回原事件和原音头。
    aliases: BTreeMap<u32, u32>,
    ties: BTreeSet<u32>,
}

fn starts(node: &SceneNode, out: &mut BTreeSet<usize>) {
    if node
        .id
        .as_ref()
        .is_some_and(|id| id.kind == IdentityKind::System)
    {
        if let Some(n) = node
            .data
            .as_ref()
            .and_then(|d| d.get("firstBar"))
            .and_then(|v| v.as_u64())
        {
            out.insert(n as usize - 1);
        }
        return;
    }
    for child in &node.k {
        starts(child, out);
    }
}

// 先看旋律是否在句尾长音或休止后再现与曲首等长的弱起。
// 后续只在按实际字宽选出的换行附近移动，禁止越过指定换行、反复和段落。
fn candidate(m: &Music, t: &Timing, i: usize, pickup: Fraction) -> Option<Fraction> {
    let bar = &m.measures[i];
    let next = m.measures.get(i + 1)?;
    let boundary = &m.boundaries[i + 1];
    if i == 0
        || bar.pickup
        || next.number.is_some()
        || next.key.is_some()
        || next.meter.is_some()
        || boundary.flow != Flow::Auto
        || !matches!(boundary.line, Barline::Single | Barline::Omitted)
        || next
            .voices
            .values()
            .flatten()
            .any(|node| matches!(node, Node::Event(e) if e.kind == EventKind::RepeatBar))
        || m.groups.iter().any(|g| {
            let first = m.measures.iter().position(|b| b.id == g.start);
            let last = m.measures.iter().position(|b| b.id == g.end);
            first.zip(last).is_some_and(|(a, b)| {
                (a..=b).contains(&i)
                    || (g.kind == BarGroupKind::RepeatBars
                        && (a.saturating_sub(b - a + 1)..a).contains(&i))
            })
        })
    {
        return None;
    }
    let capacity = t.capacity(bar.id)?;
    let cut = capacity.checked_sub(pickup).ok()?;
    if cut == Fraction::ZERO || t.capacity(m.measures[0].id) != Some(capacity) {
        return None;
    }
    let row = m
        .voices()
        .filter_map(|v| bar.voices.get(&v.id))
        .find(|row| {
            row.iter()
                .any(|node| matches!(node,Node::Event(e) if !e.hidden && e.can_anchor_slur()))
        })?;
    let mut previous: Option<&Event> = None;
    for node in row {
        let Node::Event(e) = node else { return None };
        let at = t.events.get(&e.id)?.start?;
        if at == cut && e.can_anchor_slur() && !e.hidden {
            let last = previous?;
            let length = t.events.get(&last.id)?.length?;
            let onset = t.events.get(&e.id)?.length?;
            if matches!(last.kind, EventKind::Rest) || (length > onset && length >= pickup) {
                return Some(cut);
            }
        }
        previous = Some(e);
    }
    None
}

fn duration(value: Fraction) -> Option<Duration> {
    for power in 0..=7 {
        for dots in 0..=2 {
            let d = Duration {
                unit: 1 << power,
                dots,
            };
            if d.value().ok() == Some(value) {
                return Some(d);
            }
        }
    }
    None
}

struct Split {
    left: Measure,
    right: Measure,
    ties: Vec<Mark>,
    aliases: BTreeMap<u32, u32>,
}

fn split(bar: &Measure, cut: Fraction, t: &Timing, ids: &mut Ids) -> Option<Split> {
    let mut left = bar.clone();
    let mut right = Measure::new(ids.alloc());
    let mut ties = vec![];
    let mut aliases = BTreeMap::new();
    for (&voice, nodes) in &mut left.voices {
        if nodes.is_empty() || t.total(bar.id, voice)? != t.capacity(bar.id)? {
            return None;
        }
        let mut tail = Vec::new();
        for node in std::mem::take(nodes) {
            let Node::Event(mut event) = node else {
                return None;
            };
            let time = t.events.get(&event.id)?;
            let start = time.start?;
            let end = start.checked_add(time.length?).ok()?;
            if start >= cut {
                tail.push(Node::Event(event));
                continue;
            }
            if end > cut {
                if !matches!(
                    event.kind,
                    EventKind::Chord(_) | EventKind::Rest | EventKind::BarRest | EventKind::Skip
                ) {
                    return None;
                }
                if event.kind == EventKind::BarRest {
                    event.kind = EventKind::Rest;
                }
                let mut held = event.clone();
                held.id = ids.alloc();
                aliases.insert(held.id.0, event.id.0);
                held.before.clear();
                event.after.clear();
                event.duration = Some(duration(cut.checked_sub(start).ok()?)?);
                held.duration = Some(duration(end.checked_sub(cut).ok()?)?);
                if let EventKind::Chord(notes) = &mut held.kind {
                    for note in notes {
                        let from = note.id;
                        note.id = ids.alloc();
                        note.accidental = Accidental::Auto;
                        aliases.insert(note.id.0, from.0);
                        ties.push(Mark {
                            id: ids.alloc(),
                            kind: MarkKind::Tie { from, to: note.id },
                        });
                    }
                }
                tail.push(Node::Event(held));
            }
            nodes.push(Node::Event(event));
        }
        right.voices.insert(voice, tail);
    }
    Some(Split {
        left,
        right,
        ties,
        aliases,
    })
}

pub(super) fn project(
    score: &NotaScore,
    timing: &Timing,
    pages: &[Page],
) -> Option<(NotaScore, Fragments)> {
    let m = score.music().ok()?;
    if score.print.lines != LineMode::Phrase || !m.measures.first()?.pickup {
        return None;
    }
    let first = &m.measures[0];
    let pickup = first
        .voices
        .keys()
        .filter_map(|&v| timing.total(first.id, v))
        .max()?;
    if pickup == Fraction::ZERO || pickup >= timing.capacity(first.id)? {
        return None;
    }
    let mut lines = BTreeSet::new();
    for root in pages.iter().filter_map(|p| p.root.as_ref()) {
        starts(root, &mut lines);
    }
    if lines.len() < 2 {
        return None;
    }
    let mut ids = score.ids();
    let mut splits = BTreeMap::new();
    let positions: BTreeMap<_, _> = m
        .measures
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id, i))
        .collect();
    let note_times: BTreeMap<_, _> = m
        .measures
        .iter()
        .flat_map(|b| b.voices.values().flatten())
        .filter_map(|node| {
            if let Node::Event(e) = node {
                Some(e)
            } else {
                None
            }
        })
        .flat_map(|e| e.notes().iter().map(move |n| (n.id, e.id)))
        .collect();
    for j in lines.into_iter().skip(1) {
        let i = j - 1;
        let Some(cut) = candidate(m, timing, i, pickup) else {
            continue;
        };
        let bar = &m.measures[i];
        // 固定拍位、反复房与明确分组保留整小节，不能把它们移到另一行。
        let crosses = |start: &EventId, end: &EventId| {
            let side = |id: &EventId| {
                let at = timing.events.get(id)?;
                Some((*positions.get(&at.measure)?, at.start?) >= (i, cut))
            };
            side(start) == Some(false) && side(end) == Some(true)
        };
        let blocked = m.marks.iter().any(|mark| match &mark.kind {
            MarkKind::Point {
                anchor: Anchor::Fixed(id, _) | Anchor::End(id),
                ..
            }
            | MarkKind::Navigation {
                anchor: Anchor::Fixed(id, _) | Anchor::End(id),
                ..
            } => *id == bar.id,
            MarkKind::Range {
                name, start, end, ..
            } if name == "beam" || name == "slur" || name == "phrase" => crosses(start, end),
            MarkKind::Lyric {
                start,
                end: Some(end),
                ..
            } => crosses(start, end),
            MarkKind::Tie { from, to } => note_times
                .get(from)
                .zip(note_times.get(to))
                .is_some_and(|(a, b)| crosses(a, b)),
            MarkKind::Ending { start, end, .. } => {
                let a = m.boundaries.iter().position(|b| b.id == *start);
                let b = m.boundaries.iter().position(|b| b.id == *end);
                a <= Some(i) && b > Some(i)
            }
            _ => false,
        });
        if !blocked {
            if let Some(pair) = split(bar, cut, timing, &mut ids) {
                splits.insert(i, pair);
            }
        }
    }
    if splits.is_empty() {
        return None;
    }
    let mut projected = score.clone();
    let music = projected.music_mut().ok()?;
    let mut map = Fragments::default();
    let mut continued = BTreeMap::new();
    let mut extra = vec![];
    music.measures.clear();
    music.boundaries.clear();
    for (i, bar) in m.measures.iter().enumerate() {
        map.source.push(i);
        music.boundaries.push(m.boundaries[i].clone());
        if let Some(pair) = splits.remove(&i) {
            for mark in &pair.ties {
                if let MarkKind::Tie { from, to } = mark.kind {
                    continued.insert(from, to);
                }
                map.ties.insert(mark.id.0);
            }
            extra.extend(pair.ties);
            map.aliases.extend(pair.aliases);
            music.measures.push(pair.left);
            music.boundaries.push(Boundary {
                id: ids.alloc(),
                line: Barline::Hidden,
                flow: Flow::Line,
            });
            map.source.push(i);
            music.measures.push(pair.right);
        } else {
            music.measures.push(bar.clone());
        }
    }
    music.boundaries.push(m.boundaries.last()?.clone());
    for mark in &mut music.marks {
        if let MarkKind::Tie { from, .. } = &mut mark.kind {
            if let Some(&id) = continued.get(from) {
                *from = id;
            }
        }
    }
    music.marks.extend(extra);
    Some((projected, map))
}

impl Fragments {
    pub fn restore(&self, node: &mut SceneNode) {
        if let Some(tag) = &mut node.id {
            if let Some(i) = &mut tag.measure {
                if let Some(&src) = self.source.get(*i as usize) {
                    *i = src as u32;
                }
            }
            for id in tag
                .id
                .iter_mut()
                .chain(tag.end.iter_mut())
                .chain(tag.also.iter_mut().flatten())
            {
                if let Some(&src) = self.aliases.get(id) {
                    *id = src;
                }
            }
        }
        for class in &mut node.cls {
            for prefix in ["nk-clef-", "nk-time-", "nk-key-"] {
                if let Some(tail) = class.strip_prefix(prefix) {
                    let (num, suffix) = tail.split_at(tail.find('-').unwrap_or(tail.len()));
                    if let Ok(i) = num.parse::<usize>() {
                        if let Some(src) = self.source.get(i) {
                            *class = format!("{prefix}{src}{suffix}");
                        }
                    }
                }
            }
        }
        if let Some(data) = &mut node.data {
            for key in ["firstBar", "lastBar"] {
                if let Some(v) = data.get_mut(key) {
                    if let Some(src) = v
                        .as_u64()
                        .and_then(|n| self.source.get((n as usize).saturating_sub(1)))
                    {
                        *v = (*src + 1).into();
                    }
                }
            }
            if data
                .get("markId")
                .and_then(|v| v.as_u64())
                .is_some_and(|n| self.ties.contains(&(n as u32)))
            {
                data.remove("markId");
            }
            for key in ["eventId", "noteId", "endNoteId"] {
                if let Some(v) = data.get_mut(key) {
                    if let Some(&src) = v.as_u64().and_then(|n| self.aliases.get(&(n as u32))) {
                        *v = src.into();
                    }
                }
            }
            if let Some(heads) = data.get_mut("heads").and_then(|v| v.as_array_mut()) {
                for head in heads {
                    if let Some(&src) = head["id"]
                        .as_u64()
                        .and_then(|n| self.aliases.get(&(n as u32)))
                    {
                        head["id"] = src.into();
                    }
                }
            }
        }
        for child in &mut node.k {
            self.restore(child);
        }
    }
}
