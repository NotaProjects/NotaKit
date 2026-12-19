use crate::base::geom::Rect;

/// 固定在版心坐标系上的横向采样。只比较水平相交的列，
/// 页首和页尾则使用完整墨迹。极宽谱行合并边缘列，限制内存。
#[derive(Debug)]
pub struct Profile {
    step: f64,
    offset: f64,
    columns: Vec<(f64, f64)>,
    pub top: f64,
    pub bottom: f64,
}

impl Profile {
    pub fn new(step: f64, offset: f64) -> Self {
        Self {
            step,
            offset,
            columns: Vec::new(),
            top: f64::INFINITY,
            bottom: f64::NEG_INFINITY,
        }
    }

    pub fn include(&mut self, r: Rect) {
        let index =
            |x: f64| (((x + self.offset) / self.step).floor() + 64.).clamp(0., 65535.) as usize;
        let a = index(r.left);
        let b = index(r.right);
        if self.columns.len() <= b {
            self.columns
                .resize(b + 1, (f64::INFINITY, f64::NEG_INFINITY));
        }
        for (t, b) in &mut self.columns[a..=b] {
            *t = t.min(r.top);
            *b = b.max(r.bottom);
        }
        self.top = self.top.min(r.top);
        self.bottom = self.bottom.max(r.bottom);
    }

    pub(super) fn distance(&self, next: &Self, clearance: f64) -> f64 {
        debug_assert_eq!(self.step, next.step);
        self.columns
            .iter()
            .zip(&next.columns)
            .map(|(&(_, bottom), &(top, _))| bottom - top + clearance)
            .fold(f64::NEG_INFINITY, f64::max)
    }
}
