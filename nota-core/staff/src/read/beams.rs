//! 每个声部各自连杠。空白与休止断杠，倚音不打断主音组。
use super::*;
use std::collections::BTreeSet;

pub(super) fn stems(sl: &mut StaffLayout, md: PmId) {
    let mut voices = BTreeSet::new();
    let mut lanes = BTreeMap::new();
    for &c in &sl[md].chords {
        let ch = &sl[c];
        if ch.visible() && !ch.grace() && !ch.rest() {
            voices.insert(ch.voice_index);
        }
        lanes
            .entry((ch.voice_index, ch.grace(), ch.after))
            .or_insert_with(Vec::new)
            .push(c);
    }
    let multiple = voices.len() > 1;
    for ((lane, grace, _), line) in lanes {
        let mut run = vec![];
        for c in line {
            let ch = &sl[c];
            if ch.rest()
                || ch.jp_beam_count() < 1.
                || run
                    .last()
                    .is_some_and(|&prev: &ChordId| sl[prev].beam_group != ch.beam_group)
            {
                join(sl, md, &mut run, grace, multiple);
            }
            let ch = &sl[c];
            if ch.rest() || ch.note_type() >= Fraction::int(4.) {
                continue;
            }
            let first = ch.notes[0];
            let last = ch.notes[ch.notes.len() - 1];
            let up = if multiple {
                voices.first() == Some(&lane)
            } else {
                sl.note_line(first) + sl.note_line(last) < -8.
            };
            sl[c].stem_up = up;
            sl[c].stem_len = 35. * if grace { sl.options.grace_size } else { 1. };
            if sl[c].jp_beam_count() > 0. {
                run.push(c);
            }
        }
        join(sl, md, &mut run, grace, multiple);
    }
    for c in sl[md].chords.clone() {
        let ch = &sl[c];
        if ch.rest() || !ch.beams.is_empty() || ch.stem_len <= 0. {
            continue;
        }
        let flag = ch.tail_sym(ch.stem_up);
        if let Some(bb) = get_bbox(sl.meta, &flag) {
            let scale = if ch.grace() {
                sl.options.grace_size
            } else {
                1.
            };
            sl[c].stem_len = ch.stem_len.max(((bb.ne[1] - bb.sw[1]) * 10. + 2.5) * scale);
        }
    }
}

fn join(sl: &mut StaffLayout, md: PmId, run: &mut Vec<ChordId>, grace: bool, multiple: bool) {
    if run.len() < 2 {
        run.clear();
        return;
    }
    let levels: Vec<_> = run
        .iter()
        .map(|&c| sl[c].jp_beam_count() as usize)
        .collect();
    for (i, &c) in run.iter().enumerate() {
        for k in 0..levels[i] {
            let prev = i > 0 && levels[i - 1] > k;
            let next = i + 1 < levels.len() && levels[i + 1] > k;
            sl[c].beams.push(match (prev, next) {
                (true, true) => BeamVal::Continue,
                (true, false) => BeamVal::End,
                (false, true) => BeamVal::Begin,
                _ if i == 0 => BeamVal::Forward,
                _ => BeamVal::Backward,
            })
        }
    }
    let g = sl.new_beam(BeamGroup {
        chords: std::mem::take(run),
        ..BeamGroup::default()
    });
    if !multiple {
        sl.beam_unify_stem_dir(g);
    }
    if grace {
        sl[md].grace_beams.push(g)
    } else {
        sl[md].beams.push(g)
    }
}
