//! 按段使用最终排好的音符坐标，延长线可跨系统，各段互不影响。
use super::ctx::Ctx;
use crate::model::PlacedItem;
use nota_projection::view::ast::LyricLine;
use nota_scene::{
    prims::line_item,
    scene::Node,
    text::{syllable::syllable_run, CompressMode},
};

pub(super) fn paint(
    c: &Ctx,
    root: &mut Node,
    lines: &[LyricLine],
    items: &[PlacedItem],
    ys: &[f64],
    left: f64,
) {
    let size = c.m.style.size.lyric;
    let font = c.m.style.font.lyric.at(size);
    let mode = CompressMode::parse(&c.m.style.look.punct_compress);
    for (verse, line) in lines.iter().enumerate() {
        let Some(&y) = ys.get(verse).filter(|y| y.is_finite()) else {
            continue;
        };
        if line.extensions.is_empty() && !line.syllables.iter().any(|s| s.hyphen) {
            continue;
        }
        let mut words = vec![];
        for it in items {
            let Some(Some(s)) = it.syllables.get(verse) else {
                continue;
            };
            let run = syllable_run(&s.syl.text, &font, c.env.mc, mode);
            let x = left + it.x - run.lead - run.body / 2.;
            words.push((it.src_index, x, x + run.width, s.syl.hyphen));
        }
        for &(start, end) in &line.extensions {
            let right = items
                .iter()
                .rev()
                .find(|i| end.is_none_or(|n| i.src_index == n as i64));
            let Some(right) = right else { continue };
            let x0 = start
                .and_then(|n| words.iter().find(|w| w.0 == n as i64))
                .map_or(left, |w| w.2 + size * 0.15);
            let mut x1 = left + right.x + if end.is_some() { size * 0.32 } else { 0. };
            if let Some(w) = words.iter().find(|w| start.is_none_or(|n| w.0 > n as i64)) {
                x1 = x1.min(w.1 - size * 0.15);
            }
            if x1 > x0 {
                root.push(line_item(
                    x0,
                    y + size * 0.08,
                    x1,
                    y + size * 0.08,
                    size * 0.055,
                    c.lyric_ink,
                ));
            }
        }
        for pair in words.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if !a.3 || b.1 - a.2 < size * 0.32 {
                continue;
            }
            let center = (a.2 + b.1) / 2.;
            let half = (size * 0.14).min((b.1 - a.2) * 0.3);
            root.push(line_item(
                center - half,
                y - size * 0.25,
                center + half,
                y - size * 0.25,
                size * 0.065,
                c.lyric_ink,
            ));
        }
    }
}
