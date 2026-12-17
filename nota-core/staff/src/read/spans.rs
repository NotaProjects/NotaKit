//! 范围记号从源端点直接连到版面对象。和弦排序不会改变单音关系。
use super::*;

pub(super) fn attach(sl: &mut StaffLayout, m: &ns::Music, loc: &Locations, index: &ns::Index) {
    for bar in &m.measures {
        for nodes in bar.voices.values() {
            nested(sl, loc, nodes, &mut vec![]);
        }
    }
    let mut rhythm_ties = std::collections::BTreeSet::new();
    for mark in &m.marks {
        match &mark.kind {
            ns::MarkKind::Tie { from, to } => {
                let (Some(&a), Some(&b)) = (loc.notes.get(from), loc.notes.get(to)) else {
                    continue;
                };
                if sl.options.single_line && !rhythm_ties.insert((sl[a].chord.0, sl[b].chord.0)) {
                    continue;
                }
                let p = sl[sl[sl[a].chord].measure].part;
                let id = sl.part_new_tied(p);
                sl[id].mark_id = Some(mark.id);
                sl[id].span.start_tick = sl.chord_tick(sl[a].chord);
                sl[id].span.end_tick = sl.chord_tick(sl[b].chord);
                sl[id].notes = SpanNotes {
                    start_note: Some(a),
                    end_note: Some(b),
                };
            }
            ns::MarkKind::Ending { start, end, passes } => {
                let Some(i) = m.boundaries.iter().position(|b| b.id == *start) else {
                    continue;
                };
                let Some(j) = m.boundaries.iter().position(|b| b.id == *end) else {
                    continue;
                };
                if j <= i {
                    continue;
                }
                let a = loc.measures[&m.measures[i].id];
                let b = loc.measures[&m.measures[j - 1].id];
                let e = sl.part_new_ending(PartId(0));
                sl[e].span.start_tick = sl[a].offset;
                sl[e].span.end_tick = sl[b].end_tick();
                sl[e].number = passes.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
                sl[e].has_stop = true;
                sl[e].start_measure = a;
                sl[e].end_measure = b;
            }
            ns::MarkKind::Range { name, start, end, .. } => {
                let (Some(&a), Some(&b)) = (loc.chords.get(start), loc.chords.get(end)) else {
                    continue;
                };
                if sl.options.single_line && matches!(name.as_str(), "8va" | "8vb" | "15ma" | "15mb") {
                    continue;
                }
                range(sl, a, b, name, mark.id);
                if matches!(name.as_str(), "8va" | "8vb" | "15ma" | "15mb") {
                    let shift = if name.starts_with('8') { 7. } else { 14. }
                        * if name.ends_with('a') { -1. } else { 1. };
                    let first = &index.events[start];
                    let last = &index.events[end];
                    for id in &index.sequence[first.order..=last.order] {
                        if index.events[id].voice != first.voice {
                            continue;
                        }
                        let Some(&c) = loc.chords.get(id) else {
                            continue;
                        };
                        if sl[c].rest() {
                            continue;
                        }
                        for n in sl[c].notes.clone() {
                            sl[n].written_pitch += shift;
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn range(sl: &mut StaffLayout, a: ChordId, b: ChordId, name: &str, mark: ns::MarkId) {
    let start = sl.chord_tick(a);
    let stop = sl.chord_tick(b);
    let p = sl[sl[a].measure].part;
    match name {
        "slur" | "phrase" => {
            let id = sl.part_new_slur(p);
            sl[id].mark_id = Some(mark);
            sl[id].span.start_tick = start;
            sl[id].span.end_tick = stop;
            sl[id].notes = SpanNotes {
                start_note: sl[a].notes.last().copied(),
                end_note: sl[b].notes.last().copied(),
            };
            // 乐句线固定在上方，和圆滑线共用分行、避让与命中。
            sl[id].span.above = name == "phrase";
            sl[id].auto_dir = name == "slur";
        }
        "cresc" | "dim" | "pedal" | "8va" | "8vb" | "15ma" | "15mb" => {
            let kind = match name {
                "cresc" | "dim" => LineKind::Wedge {
                    crescendo: name == "cresc",
                },
                "pedal" => LineKind::Pedal,
                _ => LineKind::Octave {
                    above: name.ends_with('a'),
                    double: name.starts_with("15"),
                },
            };
            sl[p].lines.push(SpanLine {
                mark_id: mark,
                start: a,
                end: b,
                kind,
            });
        }
        _ => {}
    }
}

fn nested(sl: &mut StaffLayout, loc: &Locations, nodes: &[ns::Node], members: &mut Vec<ChordId>) {
    for node in nodes {
        match node {
            ns::Node::Event(event) => members.extend(loc.chords.get(&event.id)),
            ns::Node::Tremolo(group) => {
                let [a, b] = group.events.each_ref().map(|e| loc.chords.get(&e.id).copied());
                members.extend(a);
                members.extend(b);
                if let (Some(a), Some(b)) = (a, b) {
                    sl[a].tremolo_start = Some(group.strokes.into());
                    sl[b].tremolo_stop = Some(group.strokes.into());
                }
            }
            ns::Node::Tuplet(group) => {
                let n = members.len();
                nested(sl, loc, &group.children, members);
                let children = &members[n..];
                let (Some(&a), Some(&b)) = (children.first(), children.last()) else {
                    continue;
                };
                let p = sl[sl[a].measure].part;
                let id = sl.part_new_tuplet(p);
                sl[id].span.start_tick = sl.chord_tick(a);
                sl[id].span.end_tick = sl[b].end_tick;
                sl[id].notes = SpanNotes {
                    start_note: sl[a].notes.first().copied(),
                    end_note: sl[b].notes.first().copied(),
                };
                sl[id].actual = group.actual;
                sl[id].bracket = group.bracket;
            }
        }
    }
}
