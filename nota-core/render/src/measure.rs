//! 原生和 Node 共用随包字体的真实字形度量。未随包分发的汉字按全角保留空间。
use nota_projection::base::geom::Rect;
use nota_scene::text::{
    browser_path_bounds,
    own::{self, Laid, OwnFace},
    svg_collapsed_text, FontMetrics, FontStyle, Positions, TextMeasurer, TextMetrics, Weight,
    NO_KERN,
};

pub struct BundledFonts;

fn face(family: &str, weight: Weight) -> &'static OwnFace {
    own::own_face(family.split(',').next().unwrap_or_default()).unwrap_or(match weight {
        Weight::Normal => &own::TINOS,
        Weight::Bold => &own::TINOS_BOLD,
    })
}

fn measure(text: &str, family: &str, size: f64, weight: Weight, features: &[String]) -> Laid {
    let font = face(family, weight);
    let kern = !features.iter().any(|f| f == NO_KERN);
    font.lay_bundled(text, size, kern)
}

impl TextMeasurer for BundledFonts {
    fn glyph(
        &self,
        text: &str,
        family: &str,
        size: f64,
        weight: Weight,
        features: &[String],
        _: FontStyle,
    ) -> TextMetrics {
        let run = measure(&svg_collapsed_text(text), family, size, weight, features);
        TextMetrics {
            width: if text.chars().count() == 1 && !text.trim().is_empty() {
                (run.width * 64. - 1e-6).ceil() / 64.
            } else {
                run.width
            },
            bbox: run.ink.unwrap_or_default(),
        }
    }

    fn positions(
        &self,
        text: &str,
        family: &str,
        size: f64,
        weight: Weight,
        features: &[String],
    ) -> Positions {
        let run = measure(text, family, size, weight, features);
        Positions {
            xs: run.xs,
            width: run.width,
        }
    }

    fn font_metrics(&self, family: &str, size: f64, weight: Weight, _: FontStyle) -> FontMetrics {
        face(family, weight).font_metrics(size)
    }

    fn path_bounds(&self, d: &str) -> Rect {
        browser_path_bounds(d)
    }
}
