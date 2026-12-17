use super::*;

pub(super) fn update_ent_pos(score: &mut StaffLayout) {
    for i in 0..score.measures.len() {
        for p in part_ids(score) {
            let Some(md) = pm_at(score, p, i) else { continue };
            for k in 0..score[md].chords.len() {
                let c = score[md].chords[k];
                if score[c].grace() || (score[c].rest() && f_eq(&score[c].dur(), &score.measures[i].dur)) {
                    continue;
                }
                let (t, x) = (score[c].offset, score.chord_ent_x(c));
                // 混排已写入各拍位，勿让二度和弦翻到另一侧的首个符头挪动其他声部的增时线。
                if score.mixed && score.measures[i].mixed_centers.contains_key(&t) {
                    continue;
                }
                score.measures[i].ent_pos.set(t, x);
            }
        }
    }
}

pub(super) fn update_data_x_pos(score: &mut StaffLayout) {
    score.data_x_placed = true;
    for p in part_ids(score) {
        for i in 0..score.measures.len() {
            let mif = MeasId(i);
            let Some(md) = pm_at(score, p, i) else { continue };
            for k in 0..score[md].harmonies.len() {
                let h = score[md].harmonies[k];
                score[h].x = score.measure_get_ent_pos(mif, &score[h].offset);
            }
            for k in 0..score[md].text_blocks.len() {
                let t = score[md].text_blocks[k];
                let tb = &score[t];
                let ink = tb.ink.bounds;
                let anchor = score.measure_get_ent_pos(mif, &tb.offset);
                let center = (ink.left + ink.right) * 0.5;
                score[t].x = if let Some((c, _)) = tb.finger {
                    crate::jprow::center(score, c) - center
                } else if tb.offset == score[mif].dur && tb.x == 0. {
                    score[mif].data_end - ink.right
                } else if tb.kind == "dynamics" {
                    anchor + 6. - center
                } else {
                    anchor + tb.x
                };
            }
        }
    }
}
