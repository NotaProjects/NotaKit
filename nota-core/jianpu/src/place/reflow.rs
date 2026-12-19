//! 先依谱面强制断点切组，再按各声部的共同列宽对超宽的组做动态规划。
//! 只返回换行的原谱小节序号。换页不移动，休止组内部不切开。
use crate::grid::{content_width, JianpuGrid};
use crate::ink::Ink;
use crate::place::spacing::{measure_widths, SpacedLine};
use crate::place::voice::{assign_lyrics, layout_voice_line, BeatCtx};
use crate::view::LSong;
use nota_projection::rhythm::system_starts;
use std::collections::BTreeSet;

pub type Widths =
    std::collections::BTreeMap<usize, (Vec<usize>, Vec<nota_projection::rhythm::MeasureWidth>)>;

pub fn reflow(
    widths: &mut Widths,
    song: &LSong,
    m: &JianpuGrid,
    ink: &Ink,
    plan: &nota_projection::phrase::LinePlan,
) -> BTreeSet<usize> {
    let width = content_width(m);
    let mut cuts = BTreeSet::new();
    if width <= 0.0 {
        return cuts;
    }
    let ctx = BeatCtx {
        meter: song.metadata.meters.first().cloned(),
        ..Default::default()
    };
    for group in song.pages.iter().flat_map(|p| &p.groups) {
        let rows: Vec<_> = group
            .voices
            .iter()
            .map(|row| {
                let mut line = layout_voice_line(&row.line, &row.ids, &row.slots, m, &ctx);
                assign_lyrics(&mut line.items, &row.line.lyrics, &row.owners);
                line
            })
            .collect();
        let lines: Vec<_> = rows
            .iter()
            .map(|line| SpacedLine::main(&line.items, &line.pad))
            .collect();
        let (measures, bars): (Vec<_>, Vec<_>) = measure_widths(&lines, m, ink).into_iter().unzip();
        widths.insert(group.first, (measures, bars));
    }
    for (measures, bars) in widths.values() {
        for i in system_starts(bars, width, measures, plan)
            .into_iter()
            .skip(1)
        {
            cuts.insert(measures[i]);
        }
    }
    cuts
}
