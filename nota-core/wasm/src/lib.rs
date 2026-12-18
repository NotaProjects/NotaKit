use nota_core::{NotaScore, RenderOptions};

#[cfg(feature = "browser")]
mod browser;
#[cfg(feature = "browser")]
mod intents;
#[cfg(feature = "browser")]
mod measure;
#[cfg(feature = "browser")]
mod relations;
#[cfg(feature = "browser")]
mod session;
#[cfg(feature = "browser")]
mod snapshot;

fn decode(input: &str, json: bool) -> Result<NotaScore, String> {
    if json {
        serde_json::from_str(input).map_err(|e| format!("NotaScore 数据无效：{e}"))
    } else {
        nota_script::parse(input)
            .map_err(|e| serde_json::to_string(&e).unwrap_or_else(|_| e.to_string()))
    }
}

fn options(input: &str) -> Result<RenderOptions, String> {
    serde_json::from_str(input).map_err(|e| format!("排版选项无效：{e}"))
}

#[cfg(not(feature = "browser"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn render_svg(input: &str, json: bool, settings: &str) -> Result<String, String> {
    let score = decode(input, json)?;
    nota_core::render_svg(&score, options(settings)?)
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn playback_timeline(input: &str, json: bool) -> Result<String, String> {
    timeline(&decode(input, json)?)
}

fn timeline(score: &NotaScore) -> Result<String, String> {
    serde_json::to_string(&nota_core::performance::build(score)?).map_err(|e| e.to_string())
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn parse_script(source: &str) -> Result<String, String> {
    serde_json::to_string(&decode(source, false)?).map_err(|e| e.to_string())
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn write_script(data: &str) -> Result<String, String> {
    nota_script::write(&decode(data, true)?)
}

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn check_script(input: &str, json: bool) -> Result<String, String> {
    let score = decode(input, json)?;
    score.validate()?;
    let timing = nota_score::timing(&score)?;
    let mut issues = serde_json::to_value(&timing.issues).map_err(|e| e.to_string())?;
    if let (Ok(music), Some(rows)) = (score.music(), issues.as_array_mut()) {
        let bars: std::collections::BTreeMap<_, _> = music
            .measures
            .iter()
            .enumerate()
            .map(|(i, measure)| (measure.id, i + 1))
            .collect();
        for (row, issue) in rows.iter_mut().zip(timing.issues) {
            if let Some(&bar) = bars.get(&issue.measure) {
                row["bar"] = bar.into();
            }
        }
    }
    Ok(issues.to_string())
}
