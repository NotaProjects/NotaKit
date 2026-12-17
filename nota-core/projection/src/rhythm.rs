//! 两种谱式共用的节奏间距与断行。节奏槽用十分之一线距，断行只要求输入单位一致。
use crate::phrase::LinePlan;
use nota_score::LineMode;
use std::collections::BTreeSet;

pub const MIN_SLOT: f64 = 22.;
pub const MEASURE_PAD: f64 = 32.;

pub fn measure_width(span: f64) -> f64 {
    span + MEASURE_PAD
}

pub fn slot_width(quarters: f64) -> f64 {
    let d = if quarters > 0. { quarters } else { 0.25 };
    MIN_SLOT.max(30. * d.powf(0.6)).max(d.floor() * MIN_SLOT)
}

#[derive(Default)]
pub struct MeasureWidth {
    pub natural: f64,
    pub minimum: f64,
    pub lead: f64,
    pub inline: f64,
    pub courtesy: f64,
    pub force_before: bool,
}

/// 返回各谱行首小节。强制断点不可跨越，末行允许适度留白。
pub fn system_starts(
    bars: &[MeasureWidth],
    avail: f64,
    ordinals: &[usize],
    plan: &LinePlan,
) -> BTreeSet<usize> {
    let n = bars.len();
    let edge = |i: usize| plan.edges.get(ordinals[i]).copied().unwrap_or_default();
    let forced = |i: usize| bars[i].force_before || edge(i).section;
    let mut best = vec![f64::INFINITY; n + 1];
    let mut from = vec![0; n + 1];
    best[0] = 0.;
    for j in 1..=n {
        from[j] = j - 1;
        let mut sum = bars[j - 1].courtesy;
        let mut tight = sum;
        for i in (0..j).rev() {
            let bar = &bars[i];
            sum += bar.natural;
            tight += bar.minimum;
            if bar.lead + tight > avail && i < j - 1 {
                break;
            }
            let count = j - i;
            if let LineMode::Fixed(limit) = plan.mode {
                if count > usize::from(limit.get()) {
                    break;
                }
                // 同样行数时优先排满前面的行。最小宽度和手动断点仍然优先。
                let cost = best[i] + 1.;
                if cost < best[j] {
                    best[j] = cost;
                    from[j] = i;
                }
                if forced(i) {
                    break;
                }
                continue;
            }
            let fill = (bar.lead + sum) / avail;
            let slack = if fill > 1. {
                (fill - 1.) * 2.
            } else if j == n || forced(j) {
                (0.5 - fill).max(0.) * 3.
            } else {
                1. - fill
            };
            let mut cost = best[i] + slack * slack * if j < n && fill < 0.5 { 3. } else { 1. };
            if plan.mode == LineMode::Phrase {
                // 四、八小节只作弱提示。长句可拆，窄版优先保留子句。
                let start = edge(i);
                let offset = ordinals[i].saturating_sub(start.origin);
                let regular = if offset % 8 == 0 {
                    0.45
                } else if offset % 4 == 0 {
                    0.36
                } else {
                    0.
                };
                // 连线跨行仍可绘制，不值得为此把一整行压到接近最小字距。
                cost += 15. * (fill - 1.).max(0.).powi(2);
                if count % 4 != 0 && count >= 3 {
                    cost += 0.16;
                }
                cost += 0.12 + (count.saturating_sub(8) as f64) * 0.22;
                if i > 0 && !forced(i) {
                    cost += start.crossing + (0.65 - regular - 0.55 * start.strength).max(0.);
                }
                if count == 1 {
                    cost += 0.75;
                }
            }
            if cost < best[j] {
                best[j] = cost;
                from[j] = i;
            }
            if forced(i) {
                break;
            }
            sum += bar.inline;
            tight += bar.inline;
        }
    }
    let mut starts = BTreeSet::from([0]);
    let mut j = n;
    while j > 0 {
        j = from[j];
        starts.insert(j);
    }
    starts
}
