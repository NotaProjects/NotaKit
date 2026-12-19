use crate::measure::{JsBackend, JsMeasure};
use crate::session::Session;
use nota_core::NotaScore;
use nota_scene::scene::smufl::MetaData;
use nota_scene::text::MeasureCtx;
use nota_scene::Env;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Engine {
    backend: JsBackend,
    meta: MetaData,
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new(measure: JsMeasure, smufl: &str) -> Result<Self, String> {
        let meta = MetaData::from_json(smufl).map_err(|e| e.to_string())?;
        Ok(Self {
            backend: JsBackend(measure),
            meta,
        })
    }

    // 录入占位符等临时命令不进入分页缓存。
    pub fn layout(
        &self,
        session: &Session,
        settings: &str,
        preview: Option<String>,
    ) -> Result<String, String> {
        let transient = preview
            .as_deref()
            .map(|cmd| session.preview(cmd))
            .transpose()?;
        let score = transient.as_ref().unwrap_or_else(|| session.editor.score());
        self.draw(score, settings, true)
    }

    pub fn render_session(
        &self,
        session: &Session,
        settings: &str,
        positions: Option<bool>,
    ) -> Result<String, String> {
        self.draw(session.editor.score(), settings, positions.unwrap_or(false))
    }

    pub fn render(
        &self,
        input: &str,
        json: bool,
        settings: &str,
        positions: Option<bool>,
    ) -> Result<String, String> {
        let score = crate::decode(input, json)?;
        self.draw(&score, settings, positions.unwrap_or(false))
    }
}

#[wasm_bindgen]
#[derive(Default)]
pub struct PageLayout {
    cache: nota_core::PageCache,
}

#[wasm_bindgen]
impl PageLayout {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn layout(&mut self, engine: &Engine, session: &Session, settings: &str) -> Result<String, String> {
        let mc = MeasureCtx::new(&engine.backend);
        let env = Env { mc: &mc, meta: Some(&engine.meta) };
        let result = self.cache.render(session.editor.document(), crate::options(settings)?, &env)?;
        serde_json::to_string(&result).map_err(|e| e.to_string())
    }
}

impl Engine {
    fn draw(&self, score: &NotaScore, settings: &str, interactive: bool) -> Result<String, String> {
        let options = crate::options(settings)?;
        let mc = MeasureCtx::new(&self.backend);
        let env = Env {
            mc: &mc,
            meta: Some(&self.meta),
        };
        let mut result = nota_core::render(score, options, &env)?;
        if !interactive {
            result.fragment.discard_hits();
        }
        serde_json::to_string(&result).map_err(|e| e.to_string())
    }
}
