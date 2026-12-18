//! 保留固定拍位，不把文字归给最近的音符或休止符。
use super::{row::Row, Lane, Reader, ZERO};
use nota_notation::symbols;
use nota_projection::{
    deconames::deco_key,
    view::ast::{LyricLine, LyricSyllable, MusicElement as El, Ornament},
};
use nota_score::*;
use std::{collections::BTreeMap, ops::Range};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelAt {
    Event(usize),
    Beat(Fraction),
    Start,
    End,
}
#[derive(Clone, Debug)]
pub struct Label {
    pub measure: usize,
    pub at: LabelAt,
    pub id: u32,
    pub below: bool,
    pub name: String,
    pub args: Vec<String>,
}
pub(super) fn ornament(name: &str, mark_id: Option<u32>) -> Ornament {
    Ornament {
        mark_id,
        name: name.into(),
        level: 0.,
        below: None,
        source: ZERO,
    }
}

impl Row {
    fn anchor(
        &self,
        r: &Reader,
        lanes: &[Lane],
        scope: Scope,
        at: Anchor,
    ) -> Option<(usize, LabelAt)> {
        let (bar, pos) = match at {
            Anchor::Before(id) | Anchor::After(id) => {
                let parent = r.index.events[&id].grace.unwrap_or(id);
                let i = self.first(parent)?;
                return Some((self.slots[i].measure, LabelAt::Event(i)));
            }
            Anchor::Fixed(m, f) => (m, LabelAt::Beat(f)),
            Anchor::Start(m) => (m, LabelAt::Start),
            Anchor::End(m) => (m, LabelAt::End),
        };
        let target = lanes.iter().find(|l| match scope {
            Scope::Voice(v) => v == l.voice,
            Scope::Staff(s) => s == l.staff,
            Scope::Global => true,
        })?;
        (*target == self.lane).then_some((r.bars[&bar], pos))
    }
    fn point(&mut self, measure: usize, at: LabelAt, id: u32, name: &str, args: &[String]) {
        if let LabelAt::Event(i) = at {
            if let El::Note(n) = &mut self.line.elements[i] {
                let key = match name {
                    "marcato" => Some("zy"),
                    "invertedMordent" => Some("sby"),
                    "fermataBelow" => Some("yc"),
                    "tremolo" => {
                        n.ornaments.push(ornament(
                            &format!("trem{}", args.first().map_or("3", String::as_str)),
                            Some(id),
                        ));
                        return;
                    }
                    _ => deco_key(name),
                };
                if let Some(k) =
                    key.filter(|_| !matches!(name, "dc" | "ds" | "fine" | "coda" | "segno"))
                {
                    let mut mark = ornament(k, Some(id));
                    mark.below = Some(name == "fermataBelow");
                    n.ornaments.push(mark);
                    return;
                }
            }
        }
        let below = args.get(1).is_some_and(|s| s == "below") || symbols::dynamic(name).is_some();
        self.labels.push(Label {
            measure,
            at,
            id,
            name: name.into(),
            args: args.to_vec(),
            below,
        });
    }
    pub(super) fn marks(&mut self, r: &Reader, range: Range<usize>, lanes: &[Lane]) -> Result<()> {
        if self.line.voice == 1. {
            for i in range.clone() {
                let number = &r.notation.numbers[i];
                if !number.text.is_empty() && (number.always || i == range.start) {
                    self.point(i, LabelAt::Start, r.music.measures[i].id.0, "barNumber", std::slice::from_ref(&number.text));
                }
            }
        }
        let mut lyrics: BTreeMap<u16, BTreeMap<usize, (&str,bool)>> = BTreeMap::new();
        let mut extensions = BTreeMap::<u16, Vec<_>>::new();
        for mark in &r.music.marks {
            let id = mark.id.0;
            match &mark.kind {
                MarkKind::Range { .. } | MarkKind::Tie { .. } => {
                    self.range_mark(r, range.clone(), id, &mark.kind)
                }
                MarkKind::Ending { .. } => self.ending(r, range.clone(), id, &mark.kind),
                MarkKind::Lyric {
                    start, end, verse, text, position
                } => {
                    let first = self.first(*start);
                    if let Some(i) = first {
                        let hyphen = matches!(position.as_deref(), Some("begin"|"middle"));
                        lyrics.entry(*verse).or_default().insert(i, (text,hyphen));
                    }
                    if let Some(end) = end {
                        let a = &r.index.events[start];
                        let b = &r.index.events[end];
                        if a.voice != self.lane.voice || a.measure >= range.end || b.measure < range.start {continue;}
                        let last = self.first(*end);
                        if first.is_none() && (range.contains(&a.measure) || (!self.lane.home && last.is_none())) {continue;}
                        lyrics.entry(*verse).or_default();
                        extensions.entry(*verse).or_default().push((first,last));
                    }
                }
                MarkKind::Point {
                    scope,
                    anchor,
                    name,
                    args,
                } => {
                    if let Some((i, at)) = self
                        .anchor(r, lanes, *scope, *anchor)
                        .filter(|(i, _)| range.contains(i))
                    {
                        if name == "space" && matches!(at, LabelAt::End) {
                            if let Some(slot) = self.slots.iter_mut().rfind(|s| s.measure == i) {
                                slot.trailing += r.spaces.get(&id).copied().unwrap_or_default();
                            }
                        } else {
                            self.point(i, at, id, name, args);
                        }
                    }
                }
                MarkKind::Navigation { anchor, name, .. } => {
                    if let Some((i, at)) = self
                        .anchor(r, lanes, Scope::Global, *anchor)
                        .filter(|(i, _)| range.contains(i))
                    {
                        self.point(i, at, id, name, &[]);
                    }
                }
                // 指法按音头排，不占用音符上方的文字层。
                MarkKind::Finger { .. } => {}
            }
        }
        for (verse, texts) in lyrics {
            let syllables = self
                .line
                .elements
                .iter()
                .enumerate()
                .filter(|(_, el)| crate::place::voice::takes_lyric(el))
                .map(|(i, _)| LyricSyllable {
                    text: texts.get(&i).map_or_else(String::new, |v|v.0.to_owned()),
                    hyphen: texts.get(&i).is_some_and(|v|v.1),
                    source: ZERO,
                    trailing_punctuation: None,
                })
                .collect();
            self.line.lyrics.push(LyricLine {
                extensions: extensions.remove(&verse).unwrap_or_default(),
                verse_from: verse.into(),
                verse_to: verse.into(),
                annotation: None,
                annotation_gap: 20.,
                syllables,
                join_brace: None,
                source: ZERO,
            });
        }
        if r.show("key") && self.line.voice == 1. {
            for i in range {
                let Some(key) = &r.music.measures[i].key else {
                    continue;
                };
                if let Some(pos) = self.slots.iter().enumerate().position(|(k, slot)| {
                    slot.measure == i && matches!(self.line.elements[k], El::Note(_))
                }) {
                    if let El::Note(n) = &mut self.line.elements[pos] {
                        let tonic = if key.ends_with('m') { 6 } else { 1 };
                        let name = key
                            .trim_end_matches('m')
                            .replace('b', "♭")
                            .replace('#', "♯");
                        n.key_label = Some(format!("转{tonic}={name}"));
                    }
                }
            }
        }
        Ok(())
    }
}
