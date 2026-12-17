use super::*;

// -----------------------------------------------------------------------
// drawBeams（render.cpp BeamLevelData::drawNormal + drawBeam）

/// 一段符杠：起止和弦（None = 短钩）、层
pub(crate) struct BeamItem {
    pub(crate) start: Option<ChordId>,
    pub(crate) end: Option<ChordId>,
    pub(crate) level: f64,
}

pub(crate) fn build_beam_items(score: &StaffLayout, chords: &[ChordId]) -> Vec<BeamItem> {
    let mut items = Vec::new();
    for lev in 0..10usize {
        let mut start: Option<ChordId> = None;
        let mut last: Option<ChordId> = None;
        let mut found = false;
        for &c in chords {
            let ch = &score[c];
            if lev >= ch.beams.len() {
                continue;
            }
            match ch.beams[lev] {
                BeamVal::Continue => last = Some(c),
                BeamVal::End => {
                    items.push(BeamItem { start, end: Some(c), level: lev as f64 });
                    found = true;
                    start = None;
                    last = None;
                }
                BeamVal::Backward => {
                    items.push(BeamItem { start: None, end: Some(c), level: lev as f64 });
                    found = true;
                }
                BeamVal::Forward => {
                    items.push(BeamItem { start: Some(c), end: None, level: lev as f64 });
                    found = true;
                }
                BeamVal::Begin => start = Some(c),
            }
        }
        if !found {
            if let (Some(_), Some(_)) = (start, last) {
                items.push(BeamItem { start, end: last, level: lev as f64 });
                found = true;
            }
        }
        if !found {
            break;
        }
    }
    items
}

/// 一组符杠。自动铺排时杠中间的休止让开符杠（`StaffLayout::beam_clear_rests`）量的杠几何与这里同一套，改一边要同改。
fn draw_beam_group(score: &StaffLayout, container: &mut Node, chords: &[ChordId], stf_y: f64, scale: f64) {
    let items = build_beam_items(score, chords);
    if items.is_empty() {
        return;
    }
    let first = chords[0];
    let last = chords[chords.len() - 1];
    let x1g = score.chord_stem_x(first);
    let y1g = score.chord_tail_y(first, true) - stf_y;
    let x2g = score.chord_stem_x(last);
    let y2g = score.chord_tail_y(last, true) - stf_y;
    let slope = if x2g != x1g { (y2g - y1g) / (x2g - x1g) } else { 0.0 };
    let hook_len = 12.0;
    let thick = 5.0 * scale;

    for it in &items {
        let (lx, mut ly);
        let up = it.start.map(|c| score[c].stem_up).or(it.end.map(|c| score[c].stem_up)).unwrap_or(true);
        let dy = -(it.level * 8.0) * (if up { -1.0 } else { 1.0 }) + (if up { 0.0 } else { -5.0 });

        if let Some(s) = it.start {
            lx = score.chord_stem_x(s);
            ly = score.chord_tail_y(s, true) - stf_y;
        } else {
            let e = it.end.expect("短钩有止和弦");
            let rx0 = score.chord_stem_x(e);
            let ry0 = score.chord_tail_y(e, true) - stf_y;
            lx = rx0 - hook_len;
            ly = ry0 - hook_len * slope;
        }
        let (rx, mut ry);
        if let Some(e) = it.end {
            rx = score.chord_stem_x(e);
            ry = score.chord_tail_y(e, true) - stf_y;
        } else {
            rx = lx + hook_len;
            ry = ly + hook_len * slope;
        }
        ly += dy * scale;
        ry += dy * scale;
        add_filled_quad(container, lx, ly, rx, ry, thick);
    }
}

pub fn draw_beams(score: &StaffLayout, container: &mut Node, md: PmId, sub_staff: usize, grace_size: f64) {
    let stf_y = score.pm_staff_y(md, sub_staff);
    let relevant = |g: &[ChordId]| g.iter().any(|&c| score[c].notes.iter().any(|&n| score.note_staff(n) == sub_staff));
    for &b in &score[md].beams {
        let grp = &score[b];
        if !relevant(&grp.chords) {
            continue;
        }
        draw_beam_group(score, container, &grp.chords, stf_y, 1.0);
    }
    for &b in &score[md].grace_beams {
        let grp = &score[b];
        if !relevant(&grp.chords) {
            continue;
        }
        draw_beam_group(score, container, &grp.chords, stf_y, grace_size);
    }
}
