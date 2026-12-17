//! 源自 Dolce crates/wasm/src/layout.rs，浏览器提供字形和路径测量。
use nota_projection::base::geom::Rect;
use nota_scene::text::{FontMetrics, FontStyle, Positions, TextMeasurer, TextMetrics, Weight};
use wasm_bindgen::prelude::*;
#[wasm_bindgen]
extern "C" {
    pub type JsMeasure;
    // 都带 `catch`：适配器里 JS 一抛错，没有 catch 的绑定会让 wasm trap、排版中途停在半截（借着的 RefCell 不复位）；
    // 接住后当量不出来（空数组，下面按 NaN / 0 兜），由排版照常走完
    #[wasm_bindgen(method, catch)]
    fn glyph(this: &JsMeasure, text: &str, family: &str, size: f64, bold: bool, features: &str, italic: bool) -> Result<Vec<f64>, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn positions(this: &JsMeasure, text: &str, family: &str, size: f64, bold: bool, features: &str) -> Result<Vec<f64>, JsValue>;
    #[wasm_bindgen(method, catch, js_name = fontMetrics)]
    fn font_metrics(this: &JsMeasure, family: &str, size: f64, bold: bool, italic: bool) -> Result<Vec<f64>, JsValue>;
    #[wasm_bindgen(method, catch, js_name = pathBounds)]
    fn path_bounds(this: &JsMeasure, d: &str) -> Result<Vec<f64>, JsValue>;
}

fn rect(a: &[f64]) -> Rect {
    let at = |i: usize| a.get(i).copied().unwrap_or(f64::NAN);
    Rect { left: at(0), top: at(1), right: at(2), bottom: at(3) }
}

pub struct JsBackend(pub JsMeasure);

impl TextMeasurer for JsBackend {
    fn glyph(&self, text: &str, family: &str, size: f64, weight: Weight, features: &[String], style: FontStyle) -> TextMetrics {
        let v = self.0.glyph(text, family, size, weight == Weight::Bold, &features.join(","), style == FontStyle::Italic).unwrap_or_default();
        TextMetrics { width: v.first().copied().unwrap_or(f64::NAN), bbox: rect(v.get(1..).unwrap_or(&[])) }
    }
    fn positions(&self, text: &str, family: &str, size: f64, weight: Weight, features: &[String]) -> Positions {
        // 量不出来时按每个码点零宽给齐笔位（引擎按码点数取 `xs[i+1]`）
        let mut xs = self.0.positions(text, family, size, weight == Weight::Bold, &features.join(",")).unwrap_or_default();
        let n = text.chars().count();
        if xs.len() != n + 1 {
            xs = vec![0.0; n + 1];
        }
        let width = xs.pop().unwrap_or(0.0);
        Positions { xs, width }
    }
    fn font_metrics(&self, family: &str, size: f64, weight: Weight, style: FontStyle) -> FontMetrics {
        let v = self.0.font_metrics(family, size, weight == Weight::Bold, style == FontStyle::Italic).unwrap_or_default();
        FontMetrics { ascent: v.first().copied().unwrap_or(0.0), descent: v.get(1).copied().unwrap_or(0.0) }
    }
    fn path_bounds(&self, d: &str) -> Rect {
        rect(&self.0.path_bounds(d).unwrap_or_default())
    }
}
