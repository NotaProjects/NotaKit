use crate::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn check(m: &Music, idx: &Index<'_>) -> Result<()> {
    let mut starts = BTreeSet::new();
    let mut ends = BTreeSet::new();
    let mut lyrics = BTreeSet::new();
    let mut beams = Vec::new();
    let mut endings = BTreeSet::new();
    let mut destinations = BTreeMap::new();
    let mut labels = BTreeSet::new();
    for mark in &m.marks {
        if let MarkKind::Navigation { name, label, .. } = &mark.kind {
            if matches!(name.as_str(), "segno" | "coda") {
                if !labels.insert((name, label)) {
                    return Err("重复的跳转目标".into());
                }
                destinations.insert(mark.id, name.as_str());
            }
        }
    }
    for mark in &m.marks {
        match &mark.kind {
            MarkKind::Tie { from, to } => {
                if !idx.valid_tie(*from, *to) || !starts.insert(from) || !ends.insert(to) {
                    return Err("延音线须连接相邻同声部的同音，且端点不能重复使用".into());
                }
            }
            MarkKind::Finger { note, text } => {
                if !idx.notes.contains_key(note) || text.is_empty() {
                    return Err("指法缺少单音或文字".into());
                }
            }
            MarkKind::Lyric {
                start,
                end,
                verse,
                text,
                ..
            } => {
                let a = idx.event(*start)?;
                if *verse == 0
                    || text.is_empty()
                    || !lyrics.insert((start, verse))
                    || a.grace.is_some()
                    || !matches!(a.event.kind, EventKind::Chord(_) | EventKind::Rhythm)
                {
                    return Err("歌词起点或段号无效，或同段歌词重复".into());
                }
                if let Some(end) = end {
                    let b = idx.event(*end)?;
                    if b.voice != a.voice || b.order <= a.order || b.grace.is_some() {
                        return Err("歌词延长线终点无效".into());
                    }
                }
            }
            MarkKind::Range {
                name, start, end, ..
            } => {
                let (a, b) = (idx.event(*start)?, idx.event(*end)?);
                if a.voice != b.voice || a.order > b.order {
                    return Err("范围必须在同一声部顺序书写".into());
                }
                if (a.grace.is_some() || b.grace.is_some())
                    && !matches!(
                        name.as_str(),
                        "beam" | "slur" | "glissando" | "circle" | "bracket"
                    )
                {
                    return Err("该范围不能以倚音为端点".into());
                }
                match name.as_str() {
                    "slur" | "phrase" => {
                        if a.order == b.order
                            || !a.event.can_anchor_slur()
                            || !b.event.can_anchor_slur()
                        {
                            return Err("圆滑线和乐句线需要两个不同的音符或节奏符头作为端点".into());
                        }
                    }
                    "glissando" => {
                        if a.order == b.order
                            || a.event.notes().is_empty()
                            || b.event.notes().is_empty()
                        {
                            return Err("滑音线需要两个有音高的端点".into());
                        }
                    }
                    "beam" => {
                        let beamable = |e: &Event| {
                            e.duration.is_some_and(|d| d.unit >= 8)
                                && matches!(e.kind, EventKind::Chord(_) | EventKind::Rhythm)
                        };
                        if a.order == b.order
                            || a.measure != b.measure
                            || a.grace != b.grace
                            || !beamable(a.event)
                            || !beamable(b.event)
                        {
                            return Err("手动连杠需要同小节两个八分或更短音符".into());
                        }
                        beams.push((a.voice, a.grace, a.order, b.order));
                    }
                    "8va" | "8vb" | "15ma" | "15mb" | "circle" | "bracket" | "cresc" | "dim"
                    | "pedal" => {}
                    _ => return Err(format!("未知范围 {name}")),
                }
            }
            MarkKind::Ending { start, end, passes } => {
                let at = |id| {
                    m.boundaries
                        .iter()
                        .position(|b| b.id == id)
                        .ok_or("房号边界不存在")
                };
                let (a, b) = (at(*start)?, at(*end)?);
                if a >= b
                    || passes.is_empty()
                    || passes.contains(&0)
                    || passes.iter().collect::<BTreeSet<_>>().len() != passes.len()
                    || (a..b).any(|i| !endings.insert(i))
                {
                    return Err("房号区间重叠或遍次无效".into());
                }
            }
            MarkKind::Point {
                scope,
                anchor,
                name,
                args,
            } => {
                let owner = resolve(m, idx, *anchor)?;
                match scope {
                    Scope::Voice(v)
                        if !m.measures[owner].voices.contains_key(v)
                            || matches!(anchor,Anchor::Before(e)|Anchor::After(e) if idx.events[e].voice!=*v) =>
                    {
                        return Err("声部记号不能落在缺席或其他声部上".into())
                    }
                    Scope::Staff(s) if !m.staves().any(|a| a.id == *s) => {
                        return Err("记号所属谱表不存在".into())
                    }
                    _ => {}
                }
                point(name, args, *anchor)?;
            }
            MarkKind::Navigation {
                anchor,
                name,
                target,
                coda,
                label,
            } => {
                resolve(m, idx, *anchor)?;
                let legal = match name.as_str() {
                    "segno" | "coda" => matches!(anchor, Anchor::Start(_)),
                    "fine" | "toCoda" => matches!(anchor, Anchor::End(_) | Anchor::Fixed(..)),
                    "dc" | "ds" | "dcAlFine" | "dsAlFine" | "dcAlCoda" | "dsAlCoda" => {
                        matches!(anchor, Anchor::End(_))
                    }
                    _ => false,
                };
                if !legal
                    || (label.is_some() && !matches!(name.as_str(), "segno" | "coda"))
                    || name.starts_with("ds") != target.is_some()
                    || name.ends_with("Coda") != coda.is_some()
                    || target.is_some_and(|id| destinations.get(&id) != Some(&"segno"))
                    || coda.is_some_and(|id| destinations.get(&id) != Some(&"coda"))
                {
                    return Err(format!("跳转 {name} 的位置或目标无效"));
                }
            }
        }
    }
    beams.sort_unstable();
    for w in beams.windows(2) {
        if w[0].0 == w[1].0 && w[0].1 == w[1].1 && w[0].3 >= w[1].2 {
            return Err("手动连杠不能重叠".into());
        }
    }
    Ok(())
}

fn resolve(m: &Music, idx: &Index<'_>, anchor: Anchor) -> Result<usize> {
    match anchor {
        Anchor::Before(id) | Anchor::After(id) => Ok(idx.event(id)?.measure),
        Anchor::Start(id) | Anchor::End(id) | Anchor::Fixed(id, _) => m
            .measures
            .iter()
            .position(|b| b.id == id)
            .ok_or_else(|| "记号引用的小节不存在".into()),
    }
}

fn point(name: &str, args: &[String], anchor: Anchor) -> Result<()> {
    let params: Vec<_> = args.iter().map(String::as_str).collect();
    let ok = match (name, params.as_slice()) {
        ("space", [mm]) => {
            millimeters(mm).is_ok() && matches!(anchor, Anchor::Before(_) | Anchor::End(_))
        }
        ("toClef", ["treble" | "bass" | "alto" | "tenor" | "percussion"]) => true,
        ("tempo", _) => valid_tempo(args),
        ("text", [_] | [_, "below" | "above"])
        | ("chord" | "label" | "roman" | "function", [_])
        | ("figures", [_, ..]) => true,
        ("tremolo", ["1" | "2" | "3" | "4"]) => true,
        ("breath" | "caesura" | "pedalUp", []) => matches!(anchor, Anchor::After(_)),
        ("pedal" | "breakBeam", []) => matches!(anchor, Anchor::Before(_)),
        (
            "pppp" | "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" | "ffff" | "sf" | "sfz"
            | "sffz" | "fp" | "fz" | "rfz" | "largo" | "adagio" | "andante" | "moderato"
            | "allegro" | "presto" | "rit" | "rall" | "accel" | "aTempo" | "tempoI" | "arpeggio"
            | "staccato" | "staccatissimo" | "tenuto" | "accent" | "marcato" | "fermata"
            | "fermataBelow" | "trill" | "mordent" | "invertedMordent" | "turn" | "invertedTurn"
            | "upBow" | "downBow" | "leftHand" | "rightHand" | "dolce" | "cantabile" | "espressivo"
            | "legato" | "cresc" | "dim" | "decresc",
            [],
        ) => true,
        _ => false,
    };
    if !ok {
        return Err(format!("记号 {name} 无效，请检查参数与位置"));
    }
    Ok(())
}
