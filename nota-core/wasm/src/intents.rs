use crate::session::Session;
use nota_score::{EventId, Result};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Session {
    /// 批量返回选区可用操作，无须先改变活动选区。
    pub fn capabilities(&self, events: Vec<u32>) -> Result<String> {
        let ids = events.into_iter().map(EventId).collect::<Vec<_>>();
        serde_json::to_string(&self.editor.capabilities(&ids)?).map_err(|e| e.to_string())
    }

    /// 具体参数由面板提供时，在隔离事务内执行与提交相同的校验。
    pub fn command_reason(&self, command: &str) -> Option<String> {
        self.preview(command)
            .and_then(|score| {
                if &score != self.editor.score() {
                    self.output_check()(&score)?;
                }
                Ok(())
            })
            .err()
    }
}
