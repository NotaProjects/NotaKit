//! 增时线与休止片段的精确拍位。五线谱和简谱层共享同一份水平位置。
use crate::model::ChordLayout;
use crate::tick::Fraction;

pub fn beats(ch: &ChordLayout) -> u32 {
    if !ch.visible() || ch.grace() || ch.repeat_mark().is_some() || ch.repeat_count > 1 {
        return 1;
    }
    if ch.measure_rest {
        return (ch.dur().to_int() as u32).max(1);
    }
    let Some(duration) = ch.event.and_then(|e| e.duration) else {
        return 1;
    };
    let scale = if ch.tremolo_start.is_some() || ch.tremolo_stop.is_some() {
        2
    } else {
        4
    };
    let dots = 1 << duration.dots;
    let n = scale * (2 * dots - 1) / (u32::from(duration.unit) * dots);
    n.max(1)
}

/// 读谱时计算一次，排版和绘制复用相同的精确拍位。
pub fn beat_slots(ch: &ChordLayout) -> nota_score::Result<Vec<Fraction>> {
    let count = beats(ch);
    if count > 4 * nota_score::Meter::MAX_BEATS {
        return Err("整小节休止的分拍数过多".into());
    }
    (1..count)
        .map(|i| ch.offset.checked_add(ch.dur().checked_scale(i, count)?))
        .collect()
}
