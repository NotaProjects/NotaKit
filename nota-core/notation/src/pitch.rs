//! 同一拍的不同音头先读同一份变音状态，再整批更新。冲突音在下一次出现时重新标明。
use super::{Notation, WrittenPitch};
use nota_score::*;
use std::collections::{BTreeMap, BTreeSet};

type Line = (StaffId, char, i8);

pub fn assign(
    music: &Music, idx: &Index, timing: &Timing, out: &mut Notation,
    bars: &std::ops::Range<usize>,
) -> Result<()> {
    let tied: BTreeSet<_> = music
        .marks
        .iter()
        .filter_map(|m| match m.kind {
            MarkKind::Tie { to, .. } => Some(to),
            _ => None,
        })
        .collect();
    let mut key = fifths(&music.key)?;
    let mut seq = idx.events_in(bars);
    for (i, bar) in music.measures.iter().take(bars.end).enumerate() {
        if let Some(name) = &bar.key {
            key = fifths(name)?;
        }
        if i < bars.start {
            continue;
        }
        let len = seq.partition_point(|e| idx.events[e].measure == i);
        let mut ids = seq[..len].to_vec();
        seq = &seq[len..];
        let onset = |id: &EventId| {
            let t = timing.events[id].start;
            let loc = &idx.events[id];
            // 倚音按原声部内先后记谱。后倚音先于同拍下一主音。
            let grace = loc.grace.map(|parent| {
                let e = idx.events[&parent].event;
                (e.before.iter().any(|g| g.id == *id), loc.order)
            });
            (
                t.is_none(),
                t,
                grace.is_none(),
                grace,
                t.is_none().then_some(loc.order),
            )
        };
        ids.sort_by_key(onset);
        let mut carry = BTreeMap::<Line, Option<i8>>::new();
        for group in ids.chunk_by(|a, b| onset(a) == onset(b)) {
            let mut changes = BTreeMap::<Line, Option<i8>>::new();
            let notes = || {
                group.iter().flat_map(|id| {
                    let event = idx.events[id].event;
                    let staff = out.staves[id];
                    event
                        .notes()
                        .iter()
                        .map(move |n| ((staff, n.pitch.step, n.pitch.octave), n, event.hidden))
                })
            };
            for (line, n, hidden) in notes() {
                if hidden {
                    continue;
                }
                let alter = Some(n.pitch.alter);
                let entry = changes.entry(line).or_insert(alter);
                if *entry != alter {
                    *entry = None;
                }
            }
            for (line, n, _) in notes() {
                let p = n.pitch;
                let natural = key_alter(p.step, key);
                let prior = carry.get(&line).copied().unwrap_or(Some(natural));
                let clash = changes.get(&line) == Some(&None);
                let show = n.accidental != Accidental::Auto
                    || clash
                    || (!tied.contains(&n.id) && prior != Some(p.alter));
                let first = (4 * key).rem_euclid(7);
                let step = "CDEFGAB".find(p.step).ok_or("无效音名")? as i8;
                let offset = step - if first == 6 { -1 } else { first };
                out.notes.insert(
                    n.id,
                    WrittenPitch {
                        degree: (offset.rem_euclid(7) + 1) as u8,
                        octave: p.octave - 4 + offset.div_euclid(7),
                        numeric: show.then_some(p.alter - natural),
                        staff: show.then_some(p.alter),
                    },
                );
            }
            carry.extend(changes);
        }
    }
    Ok(())
}
