//! 实际声部与显示谱表分开寻址。空声部保留可点击区域，缺席声部不生成占位。
use super::*;

pub(super) fn place<'d>(
    sl: &mut StaffLayout<'d>,
    music: &'d ns::Music,
    index: &ns::Index<'d>,
    timing: &ns::Timing,
    derived: &'d Derived,
    loc: &mut Locations,
    bars: &std::ops::Range<usize>,
) -> ns::Result<()> {
    for (&(bar, voice), &id) in &derived.empty {
        if !bars.contains(&sl[loc.measures[&bar]].ordinal) { continue; }
        let (p, lane) = loc.voices[&voice];
        let md = sl[p].measures[loc.measures[&bar].0];
        let ch = sl.pm_new_chord(md, ChordLayout::new(md, id, None, lane))?;
        sl.new_note(ch);
    }
    // 事件索引按原谱小节有序。只为当前页分配和弦、音头和符干对象。
    for id in index.events_in(bars) {
        let at = index.event(*id)?;
        let e = at.event;
        let t = &timing.events[id];
        let p = loc.parts[&derived.staves[id]];
        let mid = loc.measures[&t.measure];
        if sl[mid].ordinal != at.measure {
            continue;
        }
        let md = sl[p].measures[mid.0];
        if e.hidden || matches!(e.kind, ns::EventKind::Skip) {
            continue;
        }
        let mut ch = ChordLayout::new(md, id.0, Some(e), loc.voices[&at.voice].1);
        ch.offset = loc.offset(*id, timing)?;
        ch.length = t.length.map(Fraction::from_whole).transpose()?;
        ch.beam_group = derived.beams.get(id).copied();
        if let Some(parent) = at.grace {
            ch.is_grace = true;
            ch.after = index.events[&parent]
                .event
                .after
                .iter()
                .any(|n| n.id == *id);
            ch.beam_group = Some(parent.0);
        }
        if e.kind == ns::EventKind::Rest
            && t.length.is_some()
            && t.length == timing.capacity(t.measure)
        {
            ch.measure_rest = true;
        }
        let c = sl.pm_new_chord(md, ch)?;
        loc.chords.insert(e.id, c);
        if e.notes().is_empty() {
            let n = sl.new_note(c);
            if e.kind == ns::EventKind::Rhythm {
                sl[n].written_pitch = sl.note_clef_sig(n).top_pitch() - 4.;
            }
        }
        // 单线谱只投影每个音组的节奏。切回原谱时音高、和弦音和记号均仍在。
        if sl.options.single_line && !e.notes().is_empty() {
            let n = sl.new_note(c);
            sl[n].note = e.notes().first();
            sl[n].written_pitch = sl.note_clef_sig(n).top_pitch() - 4.;
            for note in e.notes() {
                loc.notes.insert(note.id, n);
            }
            continue;
        }
        for note in e.notes() {
            let n = sl.new_note(c);
            loc.notes.insert(note.id, n);
            let pitch = note.pitch;
            sl[n].note = Some(note);
            sl[n].pitch = Some(derived.notes.get(&note.id).ok_or("缺少音高记谱结果")?);
            sl[n].written_pitch =
                f64::from(pitch.octave) * 7. + "CDEFGAB".find(pitch.step).ok_or("未知音名")? as f64;
        }
    }
    for group in &music.groups {
        if group.kind != ns::BarGroupKind::RepeatBars {
            continue;
        }
        let a = sl[loc.measures[&group.start]].ordinal;
        let b = sl[loc.measures[&group.end]].ordinal;
        for bar in &music.measures[a..=b] {
            if let Some([ns::Node::Event(e)]) = bar.voices.get(&group.voice).map(Vec::as_slice) {
                if let Some(&c) = loc.chords.get(&e.id) {
                    sl[c].repeat_count = b - a + 1;
                }
            }
        }
    }
    Ok(())
}
