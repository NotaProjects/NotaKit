use nota_projection::base::geom::Rect;
use nota_scene::{scene::smufl::MetaData, text::*, Env};
// 宿主文字使用定宽测量。音乐字形、分行、命中框和 SVG 都走实际排版路径。
struct Fixed;
impl TextMeasurer for Fixed {
    fn glyph(
        &self,
        text: &str,
        _: &str,
        em: f64,
        _: Weight,
        _: &[String],
        _: FontStyle,
    ) -> TextMetrics {
        let width = 0.6 * em * text.chars().count() as f64;
        TextMetrics {
            width,
            bbox: Rect::new(0., -0.7 * em, width, 0.),
        }
    }
    fn positions(&self, text: &str, _: &str, em: f64, _: Weight, _: &[String]) -> Positions {
        let xs: Vec<_> = (0..text.chars().count())
            .map(|i| 0.6 * em * i as f64)
            .collect();
        Positions {
            width: 0.6 * em * xs.len() as f64,
            xs,
        }
    }
    fn font_metrics(&self, _: &str, em: f64, _: Weight, _: FontStyle) -> FontMetrics {
        FontMetrics {
            ascent: -0.9 * em,
            descent: 0.3 * em,
        }
    }
    fn path_bounds(&self, d: &str) -> Rect {
        browser_path_bounds(d)
    }
}

pub fn with_env<T>(f: impl FnOnce(&Env) -> T) -> T {
    static META: std::sync::OnceLock<MetaData> = std::sync::OnceLock::new();
    let meta = META.get_or_init(|| MetaData::from_json(assets::BRAVURA_METADATA).unwrap());
    let mc = MeasureCtx::new(&Fixed);
    let env = Env {
        mc: &mc,
        meta: Some(meta),
    };
    f(&env)
}
