use crate::Command;
use nota_score::*;
use serde::{Deserialize, Serialize};

mod lyrics;
pub use lyrics::{lyric_targets, LyricTargets};
mod repeats;
pub use repeats::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Relation {
    Slur {
        events: Vec<EventId>,
    },
    Tie {
        event: EventId,
        note: Option<NoteId>,
    },
    Finger {
        event: EventId,
        note: Option<NoteId>,
        mark: Option<MarkId>,
        text: Option<String>,
    },
    Accidental {
        event: EventId,
        note: Option<NoteId>,
        symbol: Option<String>,
        courtesy: bool,
    },
    Navigation {
        measure: MeasureId,
        name: String,
        args: Vec<String>,
    },
    Point {
        event: EventId,
        name: String,
        args: Vec<String>,
        mark: Option<MarkId>,
    },
    Fixed {
        measure: MeasureId,
        voice: VoiceId,
        offset: Fraction,
        name: String,
        args: Vec<String>,
    },
    Dynamic {
        event: EventId,
        name: Option<String>,
    },
    Lyrics {
        start: EventId,
        texts: Vec<String>,
        verse: Option<u16>,
        end: Option<EventId>,
    },
    LyricEnd {
        start: EventId,
        verse: u16,
        end: EventId,
    },
    LyricPosition {
        start: EventId,
        verse: u16,
        position: Option<String>,
    },
}

fn update(old: Option<MarkId>, kind: MarkKind) -> Command {
    if let Some(mark) = old {
        Command::SetMark { mark, kind }
    } else {
        Command::AddMark { kind }
    }
}
fn remove(mark: MarkId) -> Command {
    Command::DeleteMark {
        mark,
        cascade: false,
    }
}

fn lyric(m: &Music, start: EventId, verse: u16) -> Option<&Mark> {
    m.marks
        .iter()
        .find(|k| matches!(k.kind,MarkKind::Lyric{start:s,verse:v,..} if s==start && v==verse))
}

fn lyric_end(
    m: &Music,
    idx: &Index,
    start: EventId,
    verse: u16,
    end: EventId,
) -> Result<Option<EventId>> {
    if !lyrics::targets(m, idx, start, verse)?.ends.contains(&end) {
        return Err("歌词延长线不能跨声部或覆盖同段下一字".into());
    }
    Ok((start != end).then_some(end))
}

fn ties(m: &Music, idx: &Index, event: EventId, note: Option<NoteId>) -> Result<Vec<Command>> {
    let notes = idx.event(event)?.event.notes();
    if notes.is_empty() || note.is_some_and(|id| !notes.iter().any(|n| n.id == id)) {
        return Err("请选择有音高的音符".into());
    }
    let next = idx
        .next_timed(event)
        .map(|id| idx.events[&id].event.notes())
        .unwrap_or_default();
    let mut used: std::collections::BTreeSet<_> = m
        .marks
        .iter()
        .filter_map(|k| {
            if let MarkKind::Tie { to, .. } = k.kind {
                Some(to)
            } else {
                None
            }
        })
        .collect();
    let mut out = vec![];
    for n in notes {
        if note.is_some_and(|id| id != n.id) {
            continue;
        }
        if let Some(old) = m
            .marks
            .iter()
            .find(|k| matches!(k.kind,MarkKind::Tie{from,..} if from==n.id))
        {
            out.push(remove(old.id));
        } else {
            let to = next
                .iter()
                .find(|q| idx.valid_tie(n.id, q.id) && used.insert(q.id))
                .ok_or("下一音中没有对应的同音高音符")?
                .id;
            out.push(update(None, MarkKind::Tie { from: n.id, to }));
        }
    }
    Ok(out)
}

impl Relation {
    pub fn commands(self, m: &Music) -> Result<Vec<Command>> {
        let idx = m.index()?;
        let tone = |event: EventId, note: Option<NoteId>| -> Result<&Note> {
            idx.event(event)?
                .event
                .notes()
                .iter()
                .find(|n| note.is_none_or(|id| id == n.id))
                .ok_or("请先选择有音高的音符".into())
        };
        let point = |event: EventId,
                     name: String,
                     args: Vec<String>,
                     mark: Option<MarkId>|
         -> Result<Command> {
            let voice = idx.event(event)?.voice;
            let scope = mark_rules::scope(
                &name,
                m.voices().find(|v| v.id == voice).ok_or("找不到声部")?,
            );
            let anchor = if matches!(name.as_str(), "breath" | "caesura" | "pedalUp") {
                Anchor::After(event)
            } else {
                Anchor::Before(event)
            };
            let old=m.marks.iter().find(|k| {
                if mark.is_some_and(|id| id!=k.id) { return false }
                matches!(&k.kind, MarkKind::Point { anchor:a, name:n, .. }
                    if *a == anchor && (*n == name || mark_rules::dynamic(n) && mark_rules::dynamic(&name)))
            });
            if mark.is_some() && old.is_none() {
                return Err("记号不属于当前音符".into());
            }
            Ok(update(
                old.map(|k| k.id),
                MarkKind::Point {
                    scope,
                    anchor,
                    name,
                    args,
                },
            ))
        };
        Ok(vec![match self {
            Self::Slur { events } => {
                let (start, end) = crate::slur_endpoints(m, &events)?;
                let old = m.marks.iter().find(|k| {
                    matches!(&k.kind, MarkKind::Range { name, start:s, .. } if name == "slur" && *s == start)
                });
                if let Some(old) = old {
                    remove(old.id)
                } else {
                    update(
                        None,
                        MarkKind::Range {
                            name: "slur".into(),
                            args: vec![],
                            start,
                            end,
                        },
                    )
                }
            }
            Self::Tie { event, note } => return ties(m, &idx, event, note),
            Self::Finger {
                event,
                note,
                mark,
                text,
            } => {
                let note = tone(event, note)?.id;
                let old = m
                    .marks
                    .iter()
                    .find(|k| {
                        mark.is_none_or(|id| id == k.id)
                            && matches!(k.kind,MarkKind::Finger{note:n,..} if n==note)
                    })
                    .map(|k| k.id);
                if mark.is_some() && old.is_none() {
                    return Err("指法不属于所选音高".into());
                }
                if let Some(text) = text {
                    update(old, MarkKind::Finger { note, text })
                } else {
                    remove(old.ok_or("没有指法")?)
                }
            }
            Self::Accidental {
                event,
                note,
                symbol,
                courtesy,
            } => {
                let n = tone(event, note)?;
                if !courtesy
                    && ["bb", "b", "n", "#", "##"]
                        .get((n.pitch.alter + 2) as usize)
                        .copied()
                        != symbol.as_deref()
                {
                    return Err("记号与音高不符，请先修改音高".into());
                }
                Command::SetAccidental {
                    note: n.id,
                    accidental: if courtesy {
                        Accidental::Courtesy
                    } else {
                        Accidental::Force
                    },
                }
            }
            Self::Navigation {
                measure,
                name,
                args,
            } => {
                let find = |key: &str, label: Option<&String>| {
                    m.marks
                        .iter()
                        .find(|k| {
                            matches!(&k.kind, MarkKind::Navigation { name, label:l, .. }
                            if key == name && label == l.as_ref())
                        })
                        .map(|k| k.id)
                        .ok_or_else(|| format!("请先添加对应的 {key} 记号"))
                };
                let destination = matches!(name.as_str(), "segno" | "coda");
                let anchor = if destination {
                    Anchor::Start(measure)
                } else {
                    Anchor::End(measure)
                };
                let label = if destination {
                    args.first().cloned()
                } else {
                    None
                };
                let target = name
                    .starts_with("ds")
                    .then(|| find("segno", args.first()))
                    .transpose()?;
                let coda = name
                    .ends_with("Coda")
                    .then(|| find("coda", args.get(usize::from(name == "dsAlCoda"))))
                    .transpose()?;
                update(
                    None,
                    MarkKind::Navigation {
                        anchor,
                        name,
                        label,
                        target,
                        coda,
                    },
                )
            }
            Self::Point {
                event,
                name,
                args,
                mark,
            } => point(event, name, args, mark)?,
            Self::Fixed {
                measure,
                voice,
                offset,
                name,
                args,
            } => {
                let scope = mark_rules::scope(
                    &name,
                    m.voices().find(|v| v.id == voice).ok_or("找不到声部")?,
                );
                update(
                    None,
                    MarkKind::Point {
                        anchor: Anchor::Fixed(measure, offset),
                        scope,
                        name,
                        args,
                    },
                )
            }
            Self::Dynamic { event, name } => {
                if let Some(name) = name {
                    if !mark_rules::dynamic(&name) {
                        return Err("未知力度".into());
                    }
                    point(event, name, vec![], None)?
                } else {
                    idx.event(event)?;
                    return Ok(m.marks.iter().filter(|k|{
                        matches!(&k.kind, MarkKind::Point { name, anchor:Anchor::Before(id), .. }
                            if *id == event && mark_rules::dynamic(name))
                    }).map(|k|remove(k.id)).collect());
                }
            }
            Self::Lyrics {
                start,
                texts,
                verse,
                end,
            } => {
                let mut out = vec![];
                for (i, text) in texts.into_iter().enumerate() {
                    let verse = verse
                        .unwrap_or(1)
                        .checked_add(u16::try_from(i).map_err(|_| "歌词段号过大")?)
                        .filter(|v| *v > 0)
                        .ok_or("歌词段号无效")?;
                    let old = lyric(m, start, verse);
                    if text.is_empty() {
                        if let Some(k) = old {
                            out.push(remove(k.id))
                        }
                        continue;
                    }
                    let (previous, position) = match old.map(|k| &k.kind) {
                        Some(MarkKind::Lyric { end, position, .. }) => (*end, position.clone()),
                        _ => (None, None),
                    };
                    let end = if let Some(id) = end {
                        lyric_end(m, &idx, start, verse, id)?
                    } else if old.is_none() {
                        lyric_end(m, &idx, start, verse, start)?
                    } else {
                        previous
                    };
                    out.push(update(
                        old.map(|k| k.id),
                        MarkKind::Lyric {
                            start,
                            end,
                            verse,
                            text,
                            position,
                        },
                    ));
                }
                return Ok(out);
            }
            Self::LyricEnd { start, verse, end } => {
                let old = lyric(m, start, verse).ok_or("找不到歌词")?;
                let mut kind = old.kind.clone();
                if let MarkKind::Lyric { end: to, .. } = &mut kind {
                    *to = lyric_end(m, &idx, start, verse, end)?
                }
                update(Some(old.id), kind)
            }
            Self::LyricPosition {
                start,
                verse,
                position,
            } => {
                let old = lyric(m, start, verse).ok_or("找不到歌词")?;
                let mut kind = old.kind.clone();
                if let MarkKind::Lyric { position: pos, .. } = &mut kind {
                    *pos = position
                }
                update(Some(old.id), kind)
            }
        }])
    }
}
