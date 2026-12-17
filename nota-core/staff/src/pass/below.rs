//! 力度和明确要求放在下方的文字。先避开弧线与渐强线，歌词再避开文字。
use super::*;

pub(super) fn place_below(score: &mut StaffLayout) {
    for si in 0..score.systems.len() {
        let sys = SysId(si);
        for k in 0..score[sys].staves.len() {
            let part = score[sys].staves[k].part();
            let mut marks = Vec::new();
            for &m in &score[sys].measures {
                let Some(md) = pm_at(score, part, m.0) else {
                    continue;
                };
                for &t in &score[md].text_blocks {
                    if score[t].below && !score[t].ink.bounds.is_empty() {
                        marks.push((m, t));
                    }
                }
            }
            if marks.is_empty() {
                continue;
            }
            marks.sort_by_key(|&(_, t)| score[t].kind != "dynamics");
            let staff = &score[sys].staves[k];
            let mut lane = MarkLane::new(score.sys_staff_skyline(sys, k, true).below, staff.height());
            for (m, t) in marks {
                let b = score[t].ink.bounds.offset(score.measure_xpos(m) + score[t].x, 0.);
                let center = score[sys].staves[k]
                    .lines
                    .iter()
                    .find(|line| line.dynamics.contains(&Some(t)))
                    .map(|line| line.y);
                let top = center.map_or_else(|| lane.edge(b.left, b.right) + 6., |y| y - b.height() * 0.5);
                score[t].y = b.top - top;
                lane.reserve(b.left, b.right, top + b.height());
            }
        }
    }
}

/// 各段歌词沿用一条基线，仅计入与歌词横向重叠的下方指示。
pub(super) fn words_clearance(score: &StaffLayout, sys: SysId, p: PartId, lyrics: &[LyricId]) -> f64 {
    let mut edge = 0_f64;
    for &m in &score[sys].measures {
        let Some(md) = pm_at(score, p, m.0) else { continue };
        for &t in &score[md].text_blocks {
            if !score[t].below {
                continue;
            }
            let b = score[t]
                .ink
                .bounds
                .offset(score.measure_xpos(m) + score[t].x, -score[t].y);
            if b.bottom <= edge {
                continue;
            }
            if lyrics.iter().any(|&l| {
                let ly = &score[l];
                let left = score.pm_xpos(ly.measure) + ly.x + ly.x_offset;
                left < b.right + 3. && left + ly.width + 3. > b.left
            }) {
                edge = b.bottom;
            }
        }
    }
    edge
}
