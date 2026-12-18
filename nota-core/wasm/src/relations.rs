use crate::session::{json, read, Session};
use nota_edit::{preview_measure, repeat_at, CopySelection};
use nota_score::{MeasureId, Result, VoiceId};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Session {
    pub fn lyric_targets(&self, event: u32, verse: u16) -> Result<String> {
        json(&nota_edit::lyric_targets(
            self.editor.score().music()?,
            nota_score::EventId(event),
            verse,
        )?)
    }
    pub fn copy_music(&self, selection: &str) -> Result<String> {
        json(&read::<CopySelection>(selection)?.export(self.editor.score().music()?)?)
    }
    pub fn whole_bars(&self, selection: &str) -> Result<String> {
        json(&read::<CopySelection>(selection)?.whole_bars(self.editor.score().music()?)?)
    }
    pub fn repeat_at(&self, measure: u32, voice: u32) -> Result<String> {
        json(&repeat_at(
            self.editor.score().music()?,
            MeasureId(measure),
            VoiceId(voice),
        )?)
    }
    pub fn preview_measure(&self, measure: u32, action: &str) -> Result<String> {
        json(&preview_measure(
            self.editor.score().music()?,
            MeasureId(measure),
            read(action)?,
        )?)
    }
}
