//! 谱行拉伸和各声部实际占宽。
use super::Column;
use crate::model::PlacedItem;
use nota_projection::view::ast::MusicElement;

/// 水位法两端对齐（`Line.adjust`）
pub(super) fn justify(cols: &[Column], xs: &mut [f64], extra: f64, even: bool) {
    #[derive(Clone)]
    struct Info {
        i: usize,
        dist: f64,
        rate: f64,
    }
    let mut infos: Vec<Info> = vec![];
    for i in 0..cols.len().saturating_sub(1) {
        let (a, b) = (&cols[i], &cols[i + 1]);
        // 普通谱行按节奏槽分配余量，避免拉伸后长短音又变成等距。
        let rate = if even {
            if !a.bar && !b.bar { 2. } else { 1. }
        } else {
            (a.rhythm + b.rhythm) * 0.5
        };
        if rate == 0. {
            continue;
        }
        infos.push(Info {
            i,
            dist: xs[i + 1] - xs[i] - b.fixed,
            rate,
        });
    }
    if even {
        let last_bar: i64 = if cols[cols.len() - 1].bar {
            infos.len() as i64 - 1
        } else {
            -1
        };
        let mut sum = 0.0;
        for (k, it) in infos.iter().enumerate() {
            sum += if k as i64 == last_bar { 0.0 } else { it.rate };
        }
        if sum == 0.0 {
            return;
        }
        let mut moved = 0.0;
        for (k, it) in infos.iter().enumerate() {
            xs[k] += moved;
            if k as i64 != last_bar {
                moved += (extra * it.rate) / sum;
            }
        }
        let n = infos.len();
        xs[n] += moved;
        return;
    }
    nota_projection::base::js::sort_by(&mut infos, |p, q| {
        let diff = p.dist * q.rate - q.dist * p.rate;
        if diff < 0.0 {
            -1.0
        } else if diff > 0.0 {
            1.0
        } else {
            p.rate - q.rate
        }
    });
    let (mut total_dist, mut total_rate) = (0.0, 0.0);
    let mut end = 0;
    while end < infos.len() {
        let it = &infos[end];
        let share = (extra + total_dist + it.dist) / (total_rate + it.rate);
        if share < it.dist / it.rate {
            break;
        }
        total_dist += it.dist;
        total_rate += it.rate;
        end += 1;
    }
    if total_rate == 0.0 {
        return;
    }
    let share = (extra + total_dist) / total_rate;
    let mut add = vec![0.0; cols.len()];
    for it in &infos[..end] {
        add[it.i] = share * it.rate - it.dist;
    }
    let mut offset = 0.0;
    for i in 0..cols.len() {
        xs[i] += offset;
        offset += add[i];
    }
}

/// 按小节分配作答行的剩余宽度。各小节尽量等宽，密集小节至少保留自身的自然宽度。
pub(super) fn justify_answers(cols: &[Column], xs: &mut [f64], extra: f64) {
    let mut measures = Vec::new();
    let (mut start, mut left) = (0, 0.);
    for (i, col) in cols.iter().enumerate() {
        if !col.bar {
            continue;
        }
        if i > start {
            measures.push((start, i, xs[i] - left));
        }
        start = i;
        left = xs[i];
    }
    let mut widths: Vec<_> = measures.iter().map(|m| m.2).collect();
    widths.sort_by(f64::total_cmp);
    let mut available = extra + widths.iter().sum::<f64>();
    let mut target = 0.;
    for (i, &w) in widths.iter().enumerate().rev() {
        target = available / (i + 1) as f64;
        if target >= w {
            break;
        }
        available -= w;
    }
    let mut offset = 0.;
    for (first, last, w) in measures {
        for x in &mut xs[first + 1..=last] {
            *x += offset;
        }
        let grow = (target - w).max(0.);
        justify(&cols[first..=last], &mut xs[first..=last], grow, false);
        offset += grow;
    }
}

/// 把 `place_columns` 的结果写回各行
pub fn apply_placement(items: &mut [PlacedItem], placed: &[(f64, f64)]) {
    let mut left = 0.;
    for (i, (it, &(x, a))) in items.iter_mut().zip(placed).enumerate() {
        it.x = x;
        it.advance = a;
        if matches!(it.element, MusicElement::Barline(_)) {
            left = x;
        }
        if let Some(answer) = it.slot.answer {
            // 同小节其他声部可能带更多列，整小节留空一直延伸至本行的下一条小节线。
            let end = placed.get(i + 1).map_or(x + a, |p| p.0);
            let start = if answer == crate::view::Answer::Measure {
                left
            } else {
                x
            };
            it.x = (start + end) * 0.5;
            it.advance = end - start;
        }
    }
}
