use super::*;

/// 简五对照的数字、增时线和弧线已在谱带里量过。指法按和弦列堆叠，
/// 文字、节拍器再把手指数字也当作障碍。系统之间不共享留高。
pub(super) fn place_above_staff(score: &mut StaffLayout, mixed: bool) {
    for i in 0..score.parts.len() {
        if mixed {
            for staff in &mut score.parts[i].staves {
                staff.notation.set(Fraction::int(0.), Notation::Mixed);
            }
        }
        place_part_above_staff(score, PartId(i), mixed);
    }
    auto_staff_distances(score);
}

pub(super) const HARMONY_STAFF_GAP: f64 = 6.0;
pub(super) const AFTER_BAR_NUMBER: f64 = 3.0;

fn set_sign_x(score: &mut StaffLayout, s: SysId, m: MeasId, t: TextId) {
    let b = score[t].ink.bounds;
    let me = &score[m];
    let anchor = if score[t].offset >= me.dur && me.dur > Fraction::default() {
        me.data_end
    } else if score[t].offset == Fraction::default() && score[s].measures[0] != m {
        -me.sib_key_offset
    } else if me.show_bar_number && !score.options.hide_bar_number {
        Font::new(score.options.word_font.clone(), 20.).measure_text(score.mc, &me.number)
            + AFTER_BAR_NUMBER
            + b.width() * 0.5
    } else {
        return;
    };
    score[t].x = anchor - (b.left + b.right) * 0.5;
}

pub(super) fn stack_marks(
    score: &mut StaffLayout,
    s: SysId,
    k: usize,
    floor: f64,
    blocks: &[(MeasId, TextId)],
) {
    // 同一列低音的指法最靠近符头。相同音高的多个数字按原和弦书写次序。
    let rank = |t: TextId| {
        let b = &score[t];
        if let Some((c, source)) = b.finger {
            let order = score[c]
                .event
                .and_then(|event| nota_notation::stacked(event).iter().position(|n| n.id == source))
                .unwrap_or_default();
            (0, c.0, order)
        } else {
            (if b.kind == "metronome" { 2 } else { 1 }, 0, 0)
        }
    };
    let mut sorted = blocks.to_vec();
    // 普通文字同拍时先写的在上。颠倒同拍内的文字，其他拍位保持阅读顺序。
    sorted.sort_by_cached_key(|&(m, t)| (rank(t), m.0, score[t].offset, std::cmp::Reverse(t.0)));
    let mut lane = MarkLane::new(score.sys_staff_skyline(s, k, true).above, floor);
    let p = score[s].staves[k].part();
    for &e in &score[p].endings {
        if score.sys_overlap(s, &score[e].span) {
            let ep = ending_place(score, e, s, score.mixed);
            lane.reserve(ep.left, ep.right, 50. - ep.y_pos.unwrap_or_default());
        }
    }
    let mut paired = std::collections::BTreeSet::new();
    for (m, t) in sorted {
        if paired.contains(&t) {
            continue;
        }
        if matches!(score[t].kind, "segno" | "coda") {
            set_sign_x(score, s, m, t);
        }
        let r = score[t].ink.bounds.offset(score.measure_xpos(m) + score[t].x, 0.);
        if score[t].kind == "tempo-word" {
            if let Some(&(_, bpm)) = blocks.iter().find(|&&(bar, b)| {
                bar == m
                    && score[b].kind == "metronome"
                    && score[b].offset == score[t].offset
                    && !paired.contains(&b)
            }) {
                let b = score[bpm].ink.bounds;
                let left = r.right + 9.;
                let right = left + b.width();
                if right <= score.sys_width(s) {
                    let bottom = lane.edge(r.left, right) + 7.;
                    score[bpm].x = left - score.measure_xpos(m) - b.left;
                    score[bpm].y = bottom + b.bottom;
                    score[t].y = bottom + r.bottom;
                    lane.reserve(r.left, right, bottom + r.height().max(b.height()));
                    paired.insert(bpm);
                    continue;
                }
            }
        }
        let gap = if score[t].finger.is_some() { 3. } else { 7. };
        let bottom = lane.edge(r.left, r.right) + gap;
        score[t].y = bottom + r.bottom;
        lane.reserve(r.left, r.right, bottom + r.height());
    }
}
