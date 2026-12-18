use super::*;

/// 折行后按可用宽度分配小节间距。普通短谱的末行限制拉伸比例。
pub(super) fn auto_justify_systems(score: &mut StaffLayout) {
    // 连续排版时，谱内宽度和宿主指定的栏宽都要求五线谱铺满。纸张和视口只提供可用空间。
    let print = &score.score.print;
    let fixed_staff_width = !score.mixed && !score.options.single_line
        && print.paper.is_none() && print.width.is_some();
    let n_sys = score.systems.len();
    for si in 0..n_sys {
        let sys = SysId(si);
        if score[sys].measures.is_empty() {
            continue;
        }
        let avail = score.defaults.page_width
            - score.defaults.left_margin
            - score.defaults.right_margin
            - score[sys].left_margin
            - score[sys].right_margin;
        // 行首小节预留谱号/调号/拍号占位
        let m0 = score[sys].measures[0];
        let lead = auto_lead(score, score[sys].first_measure);
        score[m0].width += lead;
        // 行中转调转拍号那一截不拉伸
        let ms = score[sys].measures.clone();
        let mut attr: Vec<f64> = ms
            .iter()
            .enumerate()
            .map(|(k, &m)| if k == 0 { 0.0 } else { mid_attr_width(score, score[m].index) })
            .collect();
        // 与断行共用预告拍号的宽度，作为末小节的固定部分，不再撑长已排满的谱行。
        let last = ms.len() - 1;
        attr[last] += signatures::courtesy_space(score, score[ms[last]].index + 1);
        let mut fixed: Vec<_> = ms
            .iter()
            .map(|&m| {
                let i = score[m].index;
                auto_measure_slots(score, i).last().map_or(0., |s| s.fixed)
            })
            .collect();
        // 定宽五线谱和含答题区的末行都铺满，行首谱号宽度不参与拉伸。
        let is_last = si + 1 == n_sys;
        let fill_last = is_last && (fixed_staff_width || score.parts.iter().any(|part| {
            ms.iter().any(|&m| {
                part.measures
                    .get(score[m].index)
                    .is_some_and(|&md| score[md].chords.iter().any(|&c| score[c].answer_area))
            })
        }));
        if fill_last {
            fixed[0] += lead;
        }
        let mut sum = 0.0;
        for (i, &m) in ms.iter().enumerate() {
            sum += score[m].width - fixed[i];
        }
        if sum <= 0.0 {
            continue;
        }
        let attr_sum = attr.iter().fold(0.0, |a, b| a + b);
        let mut scale = js::max(0.0, avail - attr_sum - fixed.iter().sum::<f64>()) / sum;
        if scale < 1.0 {
            compress_system(score, sys, avail, &attr);
            continue;
        }
        if is_last && !fill_last && scale > LAST_LINE_MAX_STRETCH {
            scale = LAST_LINE_MAX_STRETCH;
        }
        for (k, &m) in ms.iter().enumerate() {
            score[m].width = (score[m].width - fixed[k]) * scale + attr[k] + fixed[k];
        }
    }
}

/// 优先收紧节奏间距。缩到墨迹下限仍放不下时保留原字宽，让宿主处理溢出。
fn compress_system(score: &mut StaffLayout, sys: SysId, avail: f64, attr: &[f64]) {
    let lead = auto_lead(score, score[sys].first_measure);
    let ms = score[sys].measures.clone();
    let nat: Vec<f64> = ms.iter().enumerate().map(|(k, &m)| score[m].width - if k == 0 { lead } else { 0.0 }).collect();
    let sum_nat = nat.iter().fold(0.0, |a, b| a + b);
    let room = avail - lead - attr.iter().fold(0.0, |a, b| a + b);
    let set = |score: &mut StaffLayout, k: usize, w: f64| {
        score[ms[k]].width = w + if k == 0 { lead } else { 0.0 } + attr[k];
    };
    if sum_nat <= 0.0 {
        return;
    }
    if room >= sum_nat {
        for (k, &w) in nat.iter().enumerate() {
            set(score, k, (w * room) / sum_nat);
        }
        return;
    }
    // 行首谱号调号之后那截净空也跟着各档收
    let lead_of = |sq: Squeeze| lead - AUTO_ATTR_GAP + squeezed_attr_gap(sq);
    let idx: Vec<usize> = ms.iter().map(|&m| score[m].index).collect();
    let total = |score: &mut StaffLayout, sq: Squeeze| {
        let mut a = 0.0;
        for &mi in &idx {
            a += squeezed_width(score, mi, sq);
        }
        a + lead_of(sq) - lead
    };
    // 整行共用一个间距系数 `s`，二分到正好铺满
    let solve = |score: &mut StaffLayout, mode: u8| -> Squeeze {
        let mut lo = 0.0;
        let mut hi = 1.0;
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if total(score, Squeeze { mode, s: mid }) > room {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Squeeze { mode, s: lo }
    };
    let sq = if total(score, Squeeze { mode: 1, s: 0.0 }) <= room {
        solve(score, 1)
    } else if total(score, Squeeze { mode: 2, s: 0.0 }) <= room {
        solve(score, 2)
    } else if total(score, Squeeze { mode: 3, s: 0.0 }) <= room {
        solve(score, 3)
    } else {
        Squeeze { mode: 3, s: 0.0 }
    };
    let ws: Vec<f64> = idx.iter().map(|&mi| squeezed_width(score, mi, sq)).collect();
    let shrink = lead - lead_of(sq);
    for (k, &w) in ws.iter().enumerate() {
        score.pass_cache.squeeze.insert(idx[k], sq);
        set(score, k, w - if k == 0 { shrink } else { 0.0 });
    }
}

/// 压过之后一个槽占多宽
pub(super) fn squeezed_slot(sl: &Slot, sq: Squeeze) -> f64 {
    match sq.mode {
        1 => js::max(sl.min, sq.s * sl.slot),
        2 => js::max(sl.hard, sq.s * sl.slot),
        3 => js::max(sl.tight, sq.s * sl.slot),
        _ => sl.tight,
    }
}

/// 压过之后行首谱号调号右缘到首音的净空
pub(super) fn squeezed_attr_gap(sq: Squeeze) -> f64 {
    match sq.mode {
        1 => AUTO_ATTR_GAP,
        2 => TIGHT_ATTR_GAP + (AUTO_ATTR_GAP - TIGHT_ATTR_GAP) * sq.s,
        _ => TIGHT_ATTR_GAP,
    }
}

/// 压过之后小节两头的留白
pub(super) fn squeezed_pad(sq: Squeeze) -> f64 {
    let full = MEASURE_PAD;
    match sq.mode {
        1 => full,
        2 => HARD_MEASURE_PAD + (full - HARD_MEASURE_PAD) * sq.s,
        3 => TIGHT_MEASURE_PAD + (HARD_MEASURE_PAD - TIGHT_MEASURE_PAD) * sq.s,
        _ => TIGHT_MEASURE_PAD,
    }
}

/// 压过之后的小节宽（不含行首谱号调号那截与行中转调）
pub(super) fn squeezed_width(score: &mut StaffLayout, mi: usize, sq: Squeeze) -> f64 {
    let slots = auto_measure_slots(score, mi);
    if slots.is_empty() {
        return js::min(auto_natural_width(score, mi), squeezed_pad(sq) + TIGHT_MIN_SLOT);
    }
    let sum = slots.iter().fold(0.0, |a, sl| a + squeezed_slot(sl, sq));
    let fixed = slots.last().unwrap().fixed - slots[0].fixed;
    js::min(auto_natural_width(score, mi), squeezed_pad(sq) + slots[0].nat + sum + fixed)
}
