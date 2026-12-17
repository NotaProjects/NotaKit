use super::*;

/// 各声部按谱表净空和局部轮廓的较大值避让。上方标记排好后重新测量。
pub fn auto_staff_distances(score: &mut StaffLayout) {
    for si in 0..score.systems.len() {
        let sys = SysId(si);
        let mut prev: Option<usize> = None;
        for k in 0..score[sys].staves.len() {
            if !score[sys].staves[k].staff_visible {
                continue;
            }
            if let Some(pk) = prev {
                let [_, bot] = score.sys_staff_get_y_bound(sys, pk);
                let [top, _] = score.sys_staff_get_y_bound(sys, k);
                let min_distance =
                    (-bot - score[sys].staves[pk].height() + top + AUTO_STAFF_GAP).max(skyline_gap(score, pk, k, sys));
                let st = &mut score.systems[si].staves[k];
                st.min_distance = min_distance;
                st.distance = js::max(st.distance, st.min_distance);
            }
            prev = Some(k);
        }
    }
}

/// 源谱版面档：两行谱按横向轮廓（`SysStaff.skyline`，`SKYLINE_BIN` 一段）算不相碰的距离，再留 `AUTO_STAFF_GAP`。
/// 上一行的低音与下一行的高音错开在不同 x 上时，整行最低对整行最高要多留一大截（钢琴两行谱原谱 61、整行比 106）。
/// 原谱距离作底、只撑不压（`auto_staff_distances` 取 max）；跨谱表的弧不算进轮廓。
fn skyline_gap(score: &StaffLayout, upper: usize, lower: usize, sys: SysId) -> f64 {
    let a = score.sys_staff_skyline(sys, upper, false);
    let b = score.sys_staff_skyline(sys, lower, false);
    skyline_need(&a.below, &b.above, score[sys].staves[upper].height()) + AUTO_STAFF_GAP
}

/// 逐段取上一行伸出谱表底线的量（`below - uh`）加下一行同一段的 `above`，取最大、不小于 0。
/// 只比两边都有的段：同一行谱里各谱表轮廓宽度相同、段数本就一样；万一不一样，多出的段对面没墨、不会相碰。
/// 某段算出 NaN 的不计（`f64::max` 取另一边），结果总是有限的。
fn skyline_need(below: &[f64], above: &[f64], uh: f64) -> f64 {
    below.iter().zip(above).fold(0.0, |need: f64, (lo, hi)| need.max(lo - uh + hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 段数不一样时只比两边都有的段；NaN 段不计，结果有限
    #[test]
    fn skyline_need_is_finite() {
        assert_eq!(skyline_need(&[40.0, 50.0], &[-5.0, 0.0], 40.0), 10.0);
        assert_eq!(skyline_need(&[40.0, 50.0, 90.0], &[-5.0, 0.0], 40.0), 10.0);
        assert_eq!(skyline_need(&[40.0], &[-5.0, 30.0], 40.0), 0.0);
        assert_eq!(skyline_need(&[f64::NAN, 45.0], &[0.0, 0.0], 40.0), 5.0);
        assert_eq!(skyline_need(&[], &[], 40.0), 0.0);
    }
}
