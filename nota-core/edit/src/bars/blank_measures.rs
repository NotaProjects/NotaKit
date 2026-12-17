use super::{blocks, boundaries};
use crate::locate::{measure_index, Slot, Target};
use crate::session::Transaction;
use crate::Selection;
use nota_score::*;

impl Transaction {
    pub(crate) fn insert_blank_measures(
        &mut self,
        after: Option<MeasureId>,
        count: u16,
    ) -> Result<()> {
        if !(1..=256).contains(&count) {
            return Err("每次可添加 1 至 256 个空小节".into());
        }
        let music = self.state.score.music_mut()?;
        let selected = &self.state.selection;
        let note = selected
            .events
            .last()
            .map(|&event| Slot::find(music, Target::Event(event)))
            .transpose()?;
        let i = match after {
            Some(id) => measure_index(music, id)? + 1,
            None => note
                .as_ref()
                .map_or(music.measures.len(), |s| s.measure + 1),
        };
        // 沿用插入点前一小节的参与声部，明确缺席的声部不自动加入。
        let voices: Vec<_> = if i == 0 {
            music.voices().map(|v| v.id).collect()
        } else {
            music.measures[i - 1].voices.keys().copied().collect()
        };
        let voice = note
            .map(|s| s.voice)
            .or(selected.voice)
            .filter(|v| voices.contains(v))
            .or_else(|| voices.first().copied())
            .ok_or("请先选择声部")?;
        blocks::confirm_sources(music, i, true)?;
        blocks::split(music, &mut self.ids, None, i, true)?;
        for pos in i..i + usize::from(count) {
            let mut bar = Measure::new(self.ids.alloc());
            for &v in &voices {
                let id = self.ids.alloc();
                let blank = Event::new(id, EventKind::BlankBar, None);
                bar.voices.insert(v, vec![Node::Event(blank)]);
                if v == voice {
                    self.state.selection = Selection {
                        events: vec![id],
                        measure: Some(bar.id),
                        voice: Some(v),
                        ..Default::default()
                    };
                }
            }
            boundaries::split(music, &mut self.ids, pos);
            music.measures.insert(pos, bar);
        }
        Ok(())
    }

    pub(crate) fn clear_measure(&mut self, measure: MeasureId) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let i = measure_index(music, measure)?;
        blocks::confirm_sources(music, i, false)?;
        blocks::split(music, &mut self.ids, None, i, false)?;
        let selected = &self.state.selection;
        let focus = selected
            .events
            .last()
            .map(|&event| Slot::find(music, Target::Event(event)))
            .transpose()?;
        let voices = &mut music.measures[i].voices;
        let voice = focus
            .filter(|s| s.measure == i)
            .map(|s| s.voice)
            .or(selected.voice)
            .filter(|v| voices.contains_key(v))
            .or_else(|| voices.keys().next().copied());
        // 只移除各声部的计时内容。统一的 relink 清理歌词、连线并保留固定拍位的记号。
        for sequence in voices.values_mut() {
            sequence.clear();
        }
        self.state.selection = Selection {
            measure: Some(measure),
            voice,
            ..Default::default()
        };
        Ok(())
    }
}
