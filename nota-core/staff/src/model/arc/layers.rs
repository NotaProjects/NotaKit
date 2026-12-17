//! 和弦延音线按来源单音分层。五线谱按书写音高区分同度，简谱跨同两列的弧全部朝上。
use super::*;
use std::collections::BTreeMap;

impl StaffLayout<'_> {
    pub(crate) fn separate_ties(&mut self, p: PartId) {
        let mut pairs = BTreeMap::new();
        for &t in &self[p].tied {
            let key = (self.tied_start_chord(t), self.tied_end_chord(t));
            pairs.entry(key).or_insert_with(Vec::new).push(t);
        }
        for ((c, _), mut ties) in pairs {
            if ties.len() < 2 {
                continue;
            }
            let notes = crate::jprow::ordered(self, c);
            ties.sort_by_cached_key(|&t| {
                let n = self[t].notes.start_note;
                notes.iter().position(|&x| Some(x) == n)
            });
            let mut same_pitch = BTreeMap::new();
            for (i, t) in ties.into_iter().enumerate() {
                let Some(n) = self[t].notes.start_note else {
                    continue;
                };
                self[t].numeric_shift = -(i as f64) * 6.;
                same_pitch
                    .entry(self[n].written_pitch as i16)
                    .or_insert_with(Vec::new)
                    .push(t);
            }
            for group in same_pitch.values().filter(|g| g.len() > 1) {
                let mut next = [3., 3.];
                for &t in group {
                    let up = self[t].span.above;
                    let gap = &mut next[usize::from(up)];
                    self[t].staff_shift = if up { -*gap } else { *gap };
                    *gap += 6.;
                }
            }
        }
    }
}
