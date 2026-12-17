use nota_score::*;

// 1/128 的复附点是可写时值的最小分度。这里只在同一层按书写量补休止，
// 外层连音比例不参与，算出最少的休止符，长度相同优先较长的放在前面。
const SCALE: u64 = 128 * 4;

pub(crate) fn split(amount: Fraction) -> Result<(Vec<Duration>, Fraction)> {
    // 即使输入的草稿很大，一次只处理一个时值的余量。
    let ticks = amount.checked_mul(Fraction::new(SCALE, 1)?)?;
    if ticks.denominator() != 1 || ticks.numerator() > SCALE * 2 {
        return Err("自动休止时值超出范围".into());
    }
    let goal = ticks.numerator() as usize;
    let mut best = vec![None; goal + 1];
    let mut count = vec![usize::MAX; goal + 1];
    count[0] = 0;
    for power in 0..=7 {
        for dots in (0..=2).rev() {
            let duration = Duration {
                unit: 1 << power,
                dots,
            };
            let value = duration
                .value()?
                .checked_mul(Fraction::new(SCALE, 1)?)?
                .numerator() as usize;
            for i in value..=goal {
                if count[i - value].saturating_add(1) < count[i] {
                    count[i] = count[i - value] + 1;
                    best[i] = Some((duration, i - value));
                }
            }
        }
    }

    let mut i = goal;
    while count[i] == usize::MAX {
        i -= 1;
    }
    let remainder = Fraction::new((goal - i) as u64, SCALE)?;
    let mut rests = Vec::with_capacity(count[i]);
    while let Some((duration, next)) = best[i] {
        rests.push(duration);
        i = next;
    }
    rests.reverse();
    Ok((rests, remainder))
}
