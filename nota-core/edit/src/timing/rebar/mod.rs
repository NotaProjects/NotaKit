//! 只有编辑拍号会重新划分小节。解析、改时值和普通插入仍允许缺拍与超拍。
mod sections;
mod split;

use crate::{locate::measure_index, session::Transaction};
use nota_score::*;
use split::Splits;
use std::collections::BTreeMap;
use std::ops::Range;

impl Transaction {
    pub(crate) fn change_meter(
        &mut self,
        at: Option<MeasureId>,
        meter: Option<Meter>,
    ) -> Result<()> {
        let m = self.state.score.music_mut()?;
        let first = at.map(|id| measure_index(m, id)).transpose()?.unwrap_or(0);
        if first == 0 {
            m.meter = meter.ok_or("谱首请使用无拍号")?;
        } else {
            m.measures[first].meter = meter;
        }
        if m.measures.is_empty() {
            return Ok(());
        }
        let active = m.measures[..=first]
            .iter()
            .rev()
            .find_map(|bar| bar.meter.as_ref())
            .unwrap_or(&m.meter);
        let Some(capacity) = active.capacity()? else {
            return Ok(());
        };
        let times = timing(&self.state.score)?;
        let m = self.state.score.music_mut()?;
        let mut splits = Splits::default();
        // 从右向左替换，未处理区间的下标始终对应原谱。
        for section in sections::sections(m, first, &times)?.into_iter().rev() {
            regroup(m, section, capacity, &times, &mut self.ids, &mut splits)?;
        }
        splits.relink(m, capacity, &mut self.warnings)?;
        if let Some(event) = self.state.selection.events.first() {
            if self.state.selection.measure.is_some() {
                let i = m.index()?.event(*event)?.measure;
                self.state.selection.measure = Some(m.measures[i].id);
            }
        }
        Ok(())
    }
}

fn regroup(
    m: &mut Music,
    range: Range<usize>,
    capacity: Fraction,
    times: &Timing,
    ids: &mut Ids,
    splits: &mut Splits,
) -> Result<()> {
    let (first, end) = (range.start, range.end);
    let mut lanes = BTreeMap::<VoiceId, Vec<Node>>::new();
    for measure in &mut m.measures[range.clone()] {
        for (voice, nodes) in std::mem::take(&mut measure.voices) {
            lanes.entry(voice).or_default().extend(nodes);
        }
    }
    let mut bars = vec![];
    for (voice, nodes) in lanes {
        let parts = splits.divide(nodes, capacity, times, ids)?;
        for (i, part) in parts.into_iter().enumerate() {
            if i == bars.len() {
                let bar = m.measures[range.clone()]
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| Measure::new(ids.alloc()));
                bars.push(bar);
            }
            bars[i].voices.insert(voice, part);
        }
    }
    // 两端的小节线仍属于原来的乐段，尤其保留反复、房号和终止线。
    let mut inside = m.boundaries[first + 1..end].to_vec();
    inside.resize_with(bars.len() - 1, || Boundary {
        line: Barline::Single,
        ..Boundary::new(ids.alloc())
    });
    splits.measures(&m.measures[range.clone()], &bars);
    m.boundaries.splice(first + 1..end, inside);
    m.measures.splice(range, bars);
    Ok(())
}
