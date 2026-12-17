//! 小节记号的笔位和墨迹。测量、避让、绘制共用同一组坐标，y 向下。
use super::*;
use nota_projection::base::geom::{Point, Rect};

#[derive(Clone, Debug, Default)]
pub struct MarkInk {
    pub bounds: Rect,
    pub runs: Vec<(usize, Point)>,
}

impl MarkInk {
    pub fn measure(t: &MeasureText, score: &StaffLayout) -> Self {
        let mut out = Self::default();
        let mut x = 0.;
        let mut y = 0.;
        let mut line_height = 0_f64;
        for (i, item) in t.data.iter().enumerate() {
            let font = &item.font;
            if item.text == "\n" {
                x = 0.;
                y += line_height.max(font.size) * 1.444;
                line_height = 0.;
                continue;
            }
            x += item.pad_before.unwrap_or(0.);
            out.runs.push((i, Point::new(x, y)));
            let fm = font.metrics(score.mc);
            let height = if score.options.text_line_height_by_size || item.music {
                item.nominal_size.unwrap_or(font.size)
            } else {
                fm.descent - fm.ascent
            };
            line_height = line_height.max(height);
            let mut rect = font.char_bound(score.mc, &item.text);
            // Bravura 的全局行高远大于单个字形。字库边界补足宿主量字时漏掉的下伸。
            if item.music {
                let scale = font.size / 4.;
                let mut dx = 0.;
                for ch in item.text.chars() {
                    let glyph = ch.to_string();
                    if let Some(b) = get_bbox(score.meta, &glyph) {
                        let box_ = Rect::new(
                            dx + b.sw[0] * scale,
                            -b.ne[1] * scale,
                            dx + b.ne[0] * scale,
                            -b.sw[1] * scale,
                        );
                        rect = rect.union(&box_);
                    }
                    dx += font.measure_text(score.mc, &glyph);
                }
            }
            if !rect.is_empty() {
                out.bounds = out.bounds.union(&rect.offset(x, y));
            }
            x += font.measure_text(score.mc, &item.text);
        }
        out
    }
}

/// 谱线外侧的局部轮廓。上下两侧都记从顶线朝外的距离。
pub(crate) struct MarkLane {
    bins: Vec<f64>,
    floor: f64,
    occupied: Vec<(f64, f64, f64)>,
}

impl MarkLane {
    pub fn new(bins: Vec<f64>, floor: f64) -> Self {
        Self {
            bins,
            floor,
            occupied: Vec::new(),
        }
    }

    pub fn edge(&self, left: f64, right: f64) -> f64 {
        let first = ((left / SKYLINE_BIN).floor() as usize).min(self.bins.len());
        let last = ((right / SKYLINE_BIN).ceil() as usize).min(self.bins.len());
        let mut edge = self.bins[first..last].iter().copied().fold(self.floor, f64::max);
        for &(x0, x1, y) in &self.occupied {
            if x0 < right + 2. && x1 + 2. > left {
                edge = edge.max(y);
            }
        }
        edge
    }

    pub fn reserve(&mut self, left: f64, right: f64, edge: f64) {
        self.occupied.push((left, right, edge));
    }
}
