//! 布局额外需要的纸面空间与跨事件记号。只引用源 ID。
use super::Extras;
use nota_notation::Notation;
use nota_score::*;

impl Extras {
    pub(super) fn collect(music: &Music, notation: &Notation) -> Result<Self> {
        let mut extras = Self::default();
        for (&(bar, voice), &id) in &notation.empty {
            extras.empty.insert(id, (bar.0, voice.0));
        }
        for bar in &music.measures {
            for nodes in bar.voices.values() {
                extras.groups(nodes, &mut vec![]);
            }
        }
        let index = &notation.index;
        for mark in &music.marks {
            match &mark.kind {
                MarkKind::Point {
                    name, anchor, args, ..
                } if name == "space" => {
                    let id = match anchor {
                        Anchor::End(_) => mark.id.0,
                        Anchor::Before(id) => id.0,
                        _ => continue,
                    };
                    extras.add_space(id, millimeters(&args[0])?);
                }
                MarkKind::Point {
                    name,
                    anchor: Anchor::Before(id) | Anchor::After(id),
                    args,
                    ..
                } if matches!(
                    name.as_str(),
                    "figures" | "turn" | "invertedTurn" | "caesura" | "pedal" | "pedalUp"
                ) =>
                {
                    extras.annotate(name, vec![id.0], args.clone());
                }
                MarkKind::Range {
                    name,
                    start,
                    end,
                    args,
                } => {
                    let a = index.event(*start)?;
                    let b = index.event(*end)?;
                    let mut params = args.clone();
                    let kind = match name.as_str() {
                        "glissando" => {
                            let position = |e: &Event| {
                                let p = e.notes()[0].pitch;
                                (p.octave, "CDEFGAB".find(p.step), p.alter)
                            };
                            params = vec![if position(a.event) > position(b.event) {
                                "down"
                            } else {
                                "up"
                            }
                            .into()];
                            "glissando"
                        }
                        "pedal" => "pedalLine",
                        "circle" | "bracket" | "8va" | "8vb" | "15ma" | "15mb" => name,
                        _ => continue,
                    };
                    let ids = index.sequence[a.order..=b.order]
                        .iter()
                        .filter_map(|id| {
                            let loc = &index.events[id];
                            (loc.voice == a.voice
                                && (loc.grace.is_none() || a.grace.is_some() || b.grace.is_some()))
                            .then_some(id.0)
                        })
                        .collect();
                    extras.annotate(kind, ids, params);
                }
                _ => {}
            }
        }
        Ok(extras)
    }

    fn groups(&mut self, nodes: &[Node], ids: &mut Vec<u32>) {
        for node in nodes {
            match node {
                Node::Event(e) => ids.push(e.id.0),
                Node::Tremolo(t) => {
                    let pair = t.events.each_ref().map(|e| e.id.0);
                    ids.extend(pair);
                    self.annotate("tremolo", pair.to_vec(), vec![t.strokes.to_string()]);
                }
                Node::Tuplet(t) => {
                    let start = ids.len();
                    self.groups(&t.children, ids);
                    self.annotate("tuplet", ids[start..].to_vec(), vec![t.actual.to_string(), (t.bracket != Some(false)).to_string()]);
                }
            }
        }
    }
}
