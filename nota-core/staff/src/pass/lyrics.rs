use super::*;

/// 歌词 y：逐 system、逐声部逐谱表取那一谱表往下伸的最低点（符头、朝下符干、下方记号与连音数字、下方弧**画出来的真实曲线底**——
/// 与绘制同一份几何 `model/arc.rs`），各 verse 行整齐地排在它下面；音符都在谱表里时也离底线留够，不贴线。
///
/// **谱表上方的歌词**（`<lyric placement="above">`，`LyricLayout.above`）摞在本谱表最高处（`autoExtent`）之上，段号小的在上；
/// 这一谱表这一行有上方的词时，下方各段从最小的段号起排（`skip`），不给分去上方的段号空出行。
/// 轮廓、`getYBound`、上方文字叠放都把上方的词算进去。
pub(super) fn auto_place_lyrics_y(score: &mut StaffLayout) {
    let font = score.defaults.lyric_font.clone();
    let fm = font.metrics(score.mc);
    let ascent = -fm.ascent;
    let row = js::max(AUTO_LYRIC_ROW, font.size * 1.1);
    let staff_gap = AUTO_LYRIC_STAFF_GAP;
    for si in 0..score.systems.len() {
        let sys = SysId(si);
        for p in part_ids(score) {
            let mut by_staff: Vec<(f64, Vec<LyricId>)> = Vec::new();
            for l in system_lyrics(score, sys, &[p]) {
                let st = score.lyric_staff(l);
                match by_staff.iter_mut().find(|(k, _)| *k == st) {
                    Some((_, v)) => v.push(l),
                    None => by_staff.push((st, vec![l])),
                }
            }
            for (staff, all) in by_staff {
                let lyrics: Vec<LyricId> = all.iter().copied().filter(|&l| !score[l].above()).collect();
                let above: Vec<LyricId> = all.iter().copied().filter(|&l| score[l].above()).collect();
                let nums = |score: &StaffLayout, ls: &[LyricId]| -> Vec<f64> {
                    let mut v: Vec<f64> = Vec::new();
                    for &l in ls {
                        let x = verse_index(&score[l].num());
                        if !v.contains(&x) {
                            v.push(x);
                        }
                    }
                    js::sort_by(&mut v, |a, b| a - b);
                    v
                };
                let skip = if !above.is_empty() {
                    nums(score, &lyrics).first().copied().unwrap_or(0.0)
                } else {
                    0.0
                };
                let k = score[sys]
                    .staves
                    .iter()
                    .position(|s| s.part() == p && s.part_staff.sub as f64 == staff);
                let [top, bottom] = k.map_or([0., 40.], |k| score.sys_staff_auto_extent(sys, k));
                let low = bottom.max(below::words_clearance(score, sys, p, &lyrics));
                let base = (low + AUTO_LYRIC_GAP).max(40.0 + staff_gap) + ascent;
                for &l in &lyrics {
                    let num = score[l].num();
                    let verse = verse_index(&num) - skip;
                    score[l].y = -(base + verse * row);
                }
                if above.is_empty() {
                    continue;
                }
                // 上方各段：段号小的在上，最大的那段贴着谱表最高处
                let top = js::min(top, -staff_gap);
                let order = nums(score, &above);
                let descent = fm.descent;
                for &l in &above {
                    let vi = verse_index(&score[l].num());
                    let idx = order.iter().position(|&x| x == vi).map_or(-1.0, |i| i as f64);
                    let kk = order.len() as f64 - 1.0 - idx;
                    score[l].y = -top + AUTO_LYRIC_GAP + descent + kk * row;
                }
            }
        }
    }
}

/// 这一行的歌词（`parts` 缺省 = 所有声部）。
fn system_lyrics(score: &StaffLayout, sys: SysId, parts: &[PartId]) -> Vec<LyricId> {
    let mut out = Vec::new();
    for &mif in &score[sys].measures {
        for &p in parts {
            if let Some(md) = pm_at(score, p, score[mif].index) {
                out.extend(score[md].lyrics.iter().copied());
            }
        }
    }
    out
}
