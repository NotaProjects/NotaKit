use super::*;

/// 分谱表确定和弦名与数字层高度，再按实际横向区间避让。
pub(super) fn place_part_above_staff(score: &mut StaffLayout, p: PartId, mixed: bool) {
    if score[p].staves.is_empty() {
        return;
    }
    score.part_calc_mixed_staff_y(p);
    let [harm_top, harm_bot] = score.harmony_band();
    for si in 0..score.systems.len() {
        let s = SysId(si);
        let sys_measures = score[s].measures.clone();
        for k in 0..score[s].staves.len() {
            if score[s].staves[k].part() != p {
                continue;
            }
            if !mixed {
                let st = &mut score.systems[si].staves[k];
                st.harmony_y = -st.min_y + HARMONY_STAFF_GAP - harm_bot - 3.0;
            }
            let harmony_y = score[s].staves[k].harmony_y;
            for &m in &sys_measures {
                let hs = score[p]
                    .measures
                    .get(score[m].index)
                    .map(|&pm| score[pm].harmonies.clone())
                    .unwrap_or_default();
                for h in hs {
                    score[h].y = harmony_y + 3.0;
                    if let Some(u) = score[h].upper {
                        score[u].y = harmony_y + 3.0 + score.harmony_row_step();
                    }
                }
            }
            // 本行有双排和弦：谱表上方的字从上排之上起排
            let upper_step = if sys_measures.iter().any(|&m| {
                score[p]
                    .measures
                    .get(score[m].index)
                    .is_some_and(|&pm| score[pm].harmonies.iter().any(|&h| score[h].upper.is_some()))
            }) {
                score.harmony_row_step()
            } else {
                0.0
            };
            if score[s].staves[k].part_staff.sub != 0 {
                continue;
            }
            let staff = &score[s].staves[k];
            let has_harmony = staff.has_harmony;
            let mut floor = if mixed { -staff.mixed_top() + 4. } else { 0. };
            if has_harmony {
                floor = floor.max(harmony_y + 3. + upper_step + harm_top);
            }
            let mut blocks = vec![];
            for &m in &sys_measures {
                let Some(&md) = score[p].measures.get(score[m].index) else {
                    continue;
                };
                for &t in &score[md].text_blocks {
                    if !score[t].below && !score[t].ink.bounds.is_empty() {
                        blocks.push((m, t));
                    }
                }
            }
            if !blocks.is_empty() {
                stack_marks(score, s, k, floor, &blocks);
            }
        }
    }
}
