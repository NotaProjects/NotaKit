//! 从原谱借用事件。只建立当前断行下的几何输入和定位信息。
mod events;
mod labels;
mod row;
mod spans;

use crate::{
    grid::{ArcEnds, NoteOverrides},
    view::{LDoc, LGroup, LPage, LRow, LSong},
};
pub use labels::{Label, LabelAt};
use nota_notation::{stacked, Notation};
use nota_projection::{
    base::SourceSpan,
    view::ast::{Metadata, Meter},
};
use nota_score::{self as s, *};
use row::Row;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    rc::Rc,
};

const ZERO: SourceSpan = SourceSpan {
    line: 0,
    column: 0,
    offset: 0,
    length: 0,
};

fn meter(m: &s::Meter) -> Option<Meter> {
    let (numerator, denominator, label) = match m {
        s::Meter::None => return None,
        s::Meter::Free => (4., 4., Some("free".into())),
        s::Meter::Fixed { groups, unit } => (
            groups.iter().map(|g| f64::from(*g)).sum(),
            f64::from(*unit),
            (groups.len() > 1).then(|| {
                groups
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join("+")
            }),
        ),
    };
    Some(Meter {
        numerator,
        denominator,
        label,
        parenthesized: false,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Lane {
    voice: VoiceId,
    staff: StaffId,
    home: bool,
    group: u32,
    brace: bool,
}

pub struct Reader<'a> {
    score: &'a NotaScore,
    music: &'a Music,
    index: &'a Index<'a>,
    time: &'a Timing,
    notation: &'a Notation<'a>,
    spaces: &'a HashMap<u32, f64>,
    lanes: Vec<Lane>,
    bars: BTreeMap<MeasureId, usize>,
}
impl<'a> Reader<'a> {
    pub fn new(
        score: &'a NotaScore,
        time: &'a Timing,
        notation: &'a Notation<'a>,
        spaces: &'a HashMap<u32, f64>,
    ) -> Result<Self> {
        let music = score.music()?;
        let index = &notation.index;
        let bars = music
            .measures
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id, i))
            .collect();
        let active = notation
            .staves
            .iter()
            .filter_map(|(id, staff)| {
                let loc = index.events.get(id)?;
                loc.grace.is_none().then_some((loc.voice, *staff))
            })
            .collect::<BTreeSet<_>>();
        let mut lanes = vec![];
        for staff in music.ordered_staves()? {
            let group = music
                .staff_groups
                .iter()
                .filter(|g| g.staves.contains(&staff.id))
                .max_by_key(|g| g.staves.len());
            for v in music.voices() {
                let home = v.staff == staff.id;
                if home || active.contains(&(v.id, staff.id)) {
                    lanes.push(Lane {
                        voice: v.id,
                        staff: staff.id,
                        home,
                        group: group.map_or(staff.id.0, |g| g.id.0),
                        brace: group.is_some_and(|g| g.brace),
                    });
                }
            }
        }
        Ok(Self {
            score,
            music,
            index,
            time,
            notation,
            spaces,
            lanes,
            bars,
        })
    }

    fn show(&self, field: &str) -> bool {
        !self.score.print.hide.iter().any(|x| x == field)
    }

    pub fn overrides(&self, out: &mut NoteOverrides) {
        for mark in &self.music.marks {
            match &mark.kind {
                MarkKind::Finger { note, text } => out
                    .fingers
                    .entry(*note)
                    .or_default()
                    .push((mark.id, text.clone())),
                MarkKind::Tie { from, to } => {
                    out.arcs.insert(
                        mark.id,
                        ArcEnds {
                            events: [self.index.notes[from].0, self.index.notes[to].0],
                            notes: Some([*from, *to]),
                        },
                    );
                }
                MarkKind::Range {
                    start, end, name, ..
                } if name == "slur" || name == "phrase" => {
                    out.arcs.insert(
                        mark.id,
                        ArcEnds {
                            events: [*start, *end],
                            notes: None,
                        },
                    );
                }
                _ => {}
            }
        }
        out.beams.extend(
            self.notation
                .beams
                .iter()
                .map(|(e, b)| (e.0, f64::from(*b))),
        );
        for (id, loc) in &self.index.events {
            let notes = stacked(loc.event);
            if notes.is_empty() {
                continue;
            }
            for n in &notes {
                if n.accidental == Accidental::Courtesy {
                    out.courtesy.insert(id.0);
                    out.courtesy.insert(n.id.0);
                }
            }
            out.note_ids
                .insert(id.0, notes.iter().map(|n| n.id.0).collect());
        }
    }

    fn metadata(&self) -> Metadata {
        let key = &self.music.key;
        let display = key.trim_end_matches('m');
        let visible = self.score.header_visible();
        let text = |field: &Option<String>| {
            field.as_deref().map(str::trim).filter(|s| visible && !s.is_empty()).map(str::to_owned)
        };
        Metadata {
            title: text(&self.score.title),
            subtitle: text(&self.score.subtitle),
            authors: if visible { self.score.credits() } else { vec![] },
            mode: self.show("key").then(|| display.to_string()),
            tonic: key.ends_with('m').then(|| "6".into()),
            meters: meter(&self.music.meter)
                .filter(|_| self.show("time"))
                .into_iter()
                .collect(),
            ..Default::default()
        }
    }

    pub fn read(&self, cuts: &BTreeSet<usize>, active: std::ops::Range<usize>, cached: &[Rc<LGroup>]) -> Result<LDoc> {
        let mut pages = vec![LPage {
            index: 0,
            groups: vec![],
        }];
        let mut first = 0;
        let mut i = 0;
        let mut group = 0;
        while i < self.music.measures.len() {
            i += self
                .notation
                .rests
                .get(&self.music.measures[i].id)
                .copied()
                .unwrap_or(1);
            let flow = self.music.boundaries[i].flow;
            if i < self.music.measures.len() && flow == Flow::Auto && !cuts.contains(&i) {
                continue;
            }
            if !active.contains(&first) {
                // 量宽时整段跳过，构造最终谱行时复用已核对断点的原始行。
                if let Some(row) = cached.get(group) {
                    pages.last_mut().unwrap().groups.push(row.clone());
                }
            } else {
                let lanes: Vec<_> = self
                    .lanes
                    .iter()
                    .copied()
                    .filter(|lane| self.present(*lane, first..i))
                    .collect();
                let mut voices = vec![];
                for (num, lane) in lanes.iter().copied().enumerate() {
                    let row = Row::new(lane, num);
                    let mut built = row.build(self, first..i, &lanes)?;
                    if num > 0 && lane.home && lanes[num-1].home && lanes[num-1].staff == lane.staff {
                        let parent: &Rc<LRow> = &voices[num-1];
                        built.local = row::local_measures(parent, &built, first..i);
                    }
                    voices.push(Rc::new(built));
                }
                pages.last_mut().unwrap().groups.push(Rc::new(LGroup {
                    first,
                    index: group,
                    system: group as f64,
                    texts: vec![],
                    voices,
                }));
            }
            first = i;
            group += 1;
            if flow == Flow::Page && i < self.music.measures.len() {
                pages.push(LPage {
                    index: pages.len(),
                    groups: vec![],
                });
            }
        }
        Ok(LDoc {
            songs: vec![LSong {
                index: 0,
                metadata: self.metadata(),
                pages,
            }],
        })
    }

    fn present(&self, lane: Lane, range: std::ops::Range<usize>) -> bool {
        self.music.measures[range].iter().any(|bar| {
            bar.voices
                .get(&lane.voice)
                .is_some_and(|nodes| (nodes.is_empty() && lane.home) || self.contains(nodes, lane))
        })
    }
    fn contains(&self, nodes: &[Node], lane: Lane) -> bool {
        let displayed = |e: &Event| self.notation.staves.get(&e.id) == Some(&lane.staff);
        nodes.iter().any(|n| match n {
            Node::Event(e) => displayed(e),
            Node::Tuplet(t) => self.contains(&t.children, lane),
            Node::Tremolo(t) => t.events.iter().any(displayed),
        })
    }
}
