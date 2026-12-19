use super::*;

/// 按小节宽度动态规划断行，谱码指定的换行和换页都不可跨越。
pub(super) fn auto_layout_widths(
    score: &mut StaffLayout, input: &[Flow],
    plan: &nota_projection::phrase::LinePlan, pages: &mut crate::pages::PagePlan,
) -> BTreeSet<usize> {
    use nota_projection::rhythm::{system_starts, MeasureWidth};
    // 局部编辑已确认小节顺序和多小节休止不变。先复用其他谱行的量宽，再用全谱重新决定断点。
    let bars = &mut pages.widths;
    bars.resize_with(score.measures.len(), MeasureWidth::default);
    for i in 0..score.measures.len() {
        if pages.updated.is_some() && !pages.bars.contains(&score.measures[i].ordinal) {
            score.measures[i].width = bars[i].natural;
            continue;
        }
        let natural = auto_natural_width(score, i);
        score.measures[i].width = natural;
        bars[i] = MeasureWidth {
            natural,
            minimum: justify::squeezed_width(score, i, Squeeze { mode: 1, s: 0.0 }),
            lead: auto_lead(score, i),
            inline: mid_attr_width(score, i),
            courtesy: signatures::courtesy_space(score, i + 1),
            force_before: input[i] != Flow::Auto,
        };
    }
    let d = &score.defaults;
    let ordinals: Vec<_> = score.measures.iter().map(|m| m.ordinal).collect();
    system_starts(bars, d.page_width - d.left_margin - d.right_margin, &ordinals, plan)
}

/// 小节的自然宽（折行与断句量宽同一把尺子）。
pub(super) fn auto_natural_width(score: &mut StaffLayout, mi: usize) -> f64 {
    let slots = auto_measure_slots(score, mi);
    let span = match slots.last() {
        Some(l) => l.nat + l.slot,
        None => AUTO_MIN_SLOT,
    };
    nota_projection::rhythm::measure_width(span)
}

/// 行首小节谱号、调号（拍号变了连拍号）占的宽，与 `layoutAttr` 同一套量法，再加首音前的净空。
pub(super) fn auto_lead(score: &StaffLayout, mi: usize) -> f64 {
    let off = score.measures[mi].offset;
    let mut key = 0.0;
    let mut time = 0.0;
    for part in &score.parts {
        for ps in &part.staves {
            if !score.options.hides("key") {
                let ks = ps.get_key(&off);
                key = js::max(key, key_change_width_calc(ks.cancel, ks.fifths));
            }
            if ps.time_change(&off) {
                time = js::max(time, time_sig_width_calc(&ps.get_time(&off), score));
            }
        }
    }
    let clef = if score.options.hides("clef") { 0.0 } else { 32.0 };
    5.0 + clef + key + time + AUTO_ATTR_GAP
}

/// 行中小节起点的换谱号、转调、转拍占宽。小节内部的换谱号由音符列留位。
pub(super) fn mid_attr_width(score: &StaffLayout, mi: usize) -> f64 {
    if mi == 0 {
        return 0.0;
    }
    let off = score.measures[mi].offset;
    let mut clef = 0.0;
    let mut key = 0.0;
    let mut time = 0.0;
    for part in &score.parts {
        for ps in &part.staves {
            if !score.options.hides("clef") && ps.clef_change(&off) {
                clef = 32.0;
            }
            if !score.options.hides("key") && ps.key_change(&off) {
                let ks = ps.get_key(&off);
                key = js::max(key, key_change_width_calc(ks.cancel, ks.fifths));
            }
            if ps.time_change(&off) {
                time = js::max(time, time_sig_width_calc(&ps.get_time(&off), score));
            }
        }
    }
    clef + key + time
}
