use crate::locate::measure_index;
use crate::session::Transaction;
use crate::{InputKind, Selection};
use nota_score::*;

impl Transaction {
    fn span(
        &mut self,
        voice: Option<VoiceId>,
        start: Option<MeasureId>,
        count: u16,
    ) -> Result<(VoiceId, MeasureId, MeasureId)> {
        if count == 0 {
            return Err("请输入正的小节数".into());
        }
        let music = self.state.score.music()?;
        let selection = &self.state.selection;
        let index = music.index()?;
        let anchor = selection.events.first().and_then(|e| index.events.get(e));
        let voice = voice
            .or_else(|| anchor.map(|p| p.voice))
            .or(selection.voice)
            .or_else(|| music.voices().next().map(|v| v.id))
            .ok_or("请先选择声部")?;
        let start = start
            .or_else(|| anchor.map(|p| music.measures[p.measure].id))
            .or(selection.measure);
        let a = start
            .map(|m| measure_index(music, m))
            .transpose()?
            .unwrap_or(0);
        let b = a + usize::from(count) - 1;
        for _ in music.measures.len()..=b {
            self.insert_measure(None, Some(voice), true, true)?;
        }
        let bars = &self.state.score.music()?.measures;
        Ok((voice, bars[a].id, bars[b].id))
    }

    pub(crate) fn fill_bars(
        &mut self,
        voice: Option<VoiceId>,
        start: Option<MeasureId>,
        count: u16,
        kind: BarGroupKind,
    ) -> Result<()> {
        if count == 1 {
            return self.fill_bar(
                voice,
                start,
                match kind {
                    BarGroupKind::MultiRest => InputKind::BarRest,
                    BarGroupKind::RepeatBars => InputKind::RepeatBar,
                },
            );
        }
        let (voice, a, b) = self.span(voice, start, count)?;
        self.group_bars(voice, a, b, kind)
    }

    pub(crate) fn fill_bar(
        &mut self,
        voice: Option<VoiceId>,
        measure: Option<MeasureId>,
        kind: InputKind,
    ) -> Result<()> {
        let kind = match kind {
            InputKind::BarRest => EventKind::BarRest,
            InputKind::RepeatBar => EventKind::RepeatBar,
            InputKind::BlankBar => EventKind::BlankBar,
            _ => return Err("请选择整小节对象".into()),
        };
        let (voice, measure, _) = self.span(voice, measure, 1)?;
        let music = self.state.score.music_mut()?;
        let i = measure_index(music, measure)?;
        crate::bars::blocks::edit_member(music, &mut self.ids, voice, i)?;
        let id = self.ids.alloc();
        music.measures[i]
            .voices
            .insert(voice, vec![Node::Event(Event::new(id, kind, None))]);
        self.state.selection = Selection {
            events: vec![id],
            voice: Some(voice),
            measure: Some(measure),
            ..Default::default()
        };
        Ok(())
    }
}
