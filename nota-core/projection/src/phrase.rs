//! 原谱小节边界上的断句依据。谱式量宽后再决定哪些边界真的换行。
use nota_score::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Default)]
pub(crate) struct Edge {
    pub section: bool,
    pub strength: f64,
    pub crossing: f64,
    pub origin: usize,
}

pub struct LinePlan {
    pub(crate) mode: LineMode,
    pub(crate) edges: Vec<Edge>,
}

impl LinePlan {
    pub fn new(mode: LineMode, music: &Music, index: &Index, timing: &Timing) -> Self {
        let edges = if mode == LineMode::Phrase {
            analyze(music, index, timing)
        } else {
            Vec::new()
        };
        Self { mode, edges }
    }
}

fn protect(edges: &mut [Edge], left: usize, right: usize, penalty: f64) {
    for edge in edges.iter_mut().take(right + 1).skip(left + 1) {
        edge.crossing = edge.crossing.max(penalty);
    }
}

fn analyze(m: &Music, index: &Index, time: &Timing) -> Vec<Edge> {
    let n = m.measures.len();
    let mut edges = vec![Edge::default(); n + 1];
    let bars: BTreeMap<_, _> = m
        .measures
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id, i))
        .collect();
    let boundaries: BTreeMap<_, _> = m
        .boundaries
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id, i))
        .collect();
    let bar = |id: &EventId| index.events[id].measure;
    let mut endings = BTreeSet::new();
    let mut sung = BTreeSet::new();
    for mark in &m.marks {
        match &mark.kind {
            MarkKind::Range {
                name, start, end, ..
            } if name == "slur" || name == "beam" => {
                protect(&mut edges, bar(start), bar(end), 0.34)
            }
            MarkKind::Tie { from, to } => protect(
                &mut edges,
                bar(&index.notes[from].0),
                bar(&index.notes[to].0),
                0.46,
            ),
            MarkKind::Ending { start, end, .. } => {
                let (a, b) = (boundaries[start], boundaries[end]);
                protect(&mut edges, a, b.saturating_sub(1), 1.5);
                endings.insert(a);
                edges[b].strength = 0.9;
            }
            MarkKind::Lyric {
                start, end, text, ..
            } => {
                let i = bar(start);
                let j = end.as_ref().map(bar).unwrap_or(i);
                sung.insert((i, index.events[start].voice));
                protect(&mut edges, i, j, 0.6);
                if text
                    .trim_end()
                    .ends_with(['，', '。', '；', '！', '？', ',', '.', ';', '!', '?'])
                {
                    edges[j + 1].strength = edges[j + 1].strength.max(0.8);
                }
            }
            MarkKind::Point {
                anchor, name, args, ..
            } => {
                let i = match anchor {
                    Anchor::Before(e) | Anchor::After(e) => bar(e),
                    Anchor::Start(b) | Anchor::End(b) | Anchor::Fixed(b, _) => bars[b],
                };
                if name == "fermata" {
                    edges[i + 1].strength = 1.;
                }
                if name == "text"
                    && args.first().is_some_and(|s| {
                        let title = s.trim().to_lowercase();
                        [
                            "前奏",
                            "间奏",
                            "尾声",
                            "主歌",
                            "副歌",
                            "变奏",
                            "var.",
                            "variation ",
                            "intro",
                            "coda",
                            "chorus",
                            "verse ",
                        ]
                        .iter()
                        .any(|prefix| title.starts_with(prefix))
                    })
                {
                    edges[i].section = true;
                }
            }
            _ => {}
        }
    }

    // 相邻反复房尽量同排。后一房结束才是下一句的起点。
    for mark in &m.marks {
        if let MarkKind::Ending { end, .. } = &mark.kind {
            let b = boundaries[end];
            if endings.contains(&b) {
                edges[b].crossing = 1.2;
            }
        }
    }

    // 优先有歌词的声部，其次按谱表顺序取有旋律的声部。倚音不改变指纹。
    let mut voices = BTreeMap::<_, Vec<&Event>>::new();
    for id in &index.sequence {
        let loc = &index.events[id];
        if loc.grace.is_none() && !loc.event.hidden && !matches!(loc.event.kind, EventKind::Skip) {
            voices
                .entry((loc.measure, loc.voice))
                .or_default()
                .push(loc.event);
        }
    }
    let mut melody = Vec::with_capacity(n);
    let pickup = m
        .measures
        .first()
        .filter(|b| b.pickup)
        .and_then(|b| b.voices.keys().filter_map(|&v| time.total(b.id, v)).max());
    let mut origin = 0;
    for (i, measure) in m.measures.iter().enumerate() {
        let boundary = &m.boundaries[i];
        let edge = &mut edges[i];
        edge.section |= measure.number.as_deref() == Some("1") || boundary.flow != Flow::Auto;
        if matches!(
            boundary.line,
            Barline::Double | Barline::Final | Barline::Repeat { end: Some(_), .. }
        ) {
            edge.strength = 1.;
            origin = i;
        }
        if edge.section || (i > 0 && matches!(boundary.line, Barline::Repeat { start: true, .. })) {
            origin = i;
        }
        edge.origin = origin;
        let row = m
            .voices()
            .filter_map(|v| {
                let events = voices.get(&(i, v.id))?;
                Some((
                    !sung.contains(&(i, v.id)),
                    !events.iter().any(|e| e.can_anchor_slur()),
                    events,
                ))
            })
            .min_by_key(|(silent, rest, _)| (*silent, *rest));
        let mut pitches = Vec::new();
        if let Some((_, _, events)) = row {
            for event in events {
                if let Some(p) = event
                    .notes()
                    .iter()
                    .map(|note| note.pitch)
                    .max_by_key(|p| (p.octave, "CDEFGAB".find(p.step), p.alter))
                {
                    pitches.push((p.step, p.alter, p.octave));
                }
            }
            if let Some(span) = pickup {
                if let Some(cut) = time
                    .capacity(measure.id)
                    .and_then(|cap| cap.checked_sub(span).ok())
                {
                    if events.windows(2).any(|pair| {
                        let (a, b) = (&time.events[&pair[0].id], &time.events[&pair[1].id]);
                        b.start == Some(cut)
                            && pair[1].can_anchor_slur()
                            && (a.length > b.length || pair[0].kind == EventKind::Rest)
                    }) {
                        edges[i + 1].strength = 1.;
                    }
                }
            }
            let last = events.last().unwrap();
            let len = |e: &Event| {
                time.events
                    .get(&e.id)
                    .and_then(|t| t.length)
                    .map_or(0., |d| d.as_f64())
            };
            let duration = len(last);
            let rest = matches!(last.kind, EventKind::Rest | EventKind::BarRest);
            if rest
                || duration >= 0.5
                || events
                    .iter()
                    .map(|e| len(e))
                    .any(|d| d > 0. && duration >= 2. * d)
            {
                edges[i + 1].strength = edges[i + 1].strength.max(0.55);
            }
        }
        melody.push(pitches);
    }
    // 四小节旋律再现时只奖励片段起点，避免连续重复音造成处处可断。
    let mut seen = BTreeMap::new();
    for (i, part) in melody.windows(4).enumerate() {
        if part.iter().any(Vec::is_empty) || part.iter().all(|p| p == &part[0]) {
            continue;
        }
        let first = *seen.entry(part).or_insert(i);
        if i >= first + 4 && (first == 0 || melody[i - 1] != melody[first - 1]) {
            for k in [first, i] {
                edges[k].strength = edges[k].strength.max(0.75);
            }
        }
    }
    edges
}
