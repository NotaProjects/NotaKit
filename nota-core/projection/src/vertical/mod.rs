//! 谱行内部由谱式定位。这里统一按向下为正的行原点计算间距、换页和页内分布。
mod profile;
pub use profile::Profile;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct SystemBlock {
    pub top: f64,
    pub bottom: f64,
    pub break_before: bool,
    pub ink: Rc<Profile>,
}

impl SystemBlock {
    fn distance(&self, next: &Self, spec: &PaginateSpec) -> f64 {
        (self.bottom + spec.gap - next.top).max(self.ink.distance(&next.ink, spec.clearance))
    }
    pub fn end(&self) -> f64 {
        self.bottom.max(self.ink.bottom)
    }
}

pub struct PaginateSpec {
    /// 自然行距，若占位已含行距则为零。
    pub gap: f64,
    /// 已有空白足够时不再叠加。
    pub clearance: f64,
    pub spread: Option<f64>,
}

/// 返回逐页的 (行号, 原点 y)。每个新页重新取版心，不继承跨页避让。
pub fn paginate(
    blocks: &[SystemBlock],
    spec: &PaginateSpec,
    mut limits: impl FnMut(usize) -> (f64, f64),
) -> Vec<Vec<(usize, f64)>> {
    let mut pages = Vec::new();
    let mut first = 0;
    while first < blocks.len() {
        let (top, bottom) = limits(pages.len());
        let start = &blocks[first];
        let mut y = top - start.top.min(start.ink.top);
        let mut page = vec![(first, y)];
        let mut end = first + 1;
        let mut extra = f64::INFINITY;
        while end < blocks.len() && !blocks[end].break_before {
            let block = &blocks[end];
            y += blocks[end - 1].distance(block, spec);
            let remaining = bottom - (y + block.end());
            if remaining < 0. {
                break;
            }
            extra = extra.min(remaining / (end - first) as f64);
            page.push((end, y));
            end += 1;
        }
        if let Some(max_gap) = spec.spread {
            if bottom.is_finite() && page.len() > 1 {
                let add = extra.min((max_gap - spec.gap).max(0.));
                for (i, (_, y)) in page.iter_mut().enumerate() {
                    *y += i as f64 * add;
                }
            }
        }
        pages.push(page);
        first = end;
    }
    pages
}

/// 局部更新时，未替换页上的行原点也必须和旧的 SVG、命中表一致。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub page: usize,
    pub y: f64,
}

impl Placement {
    pub fn compatible(self, old: Self, updated: usize) -> bool {
        self.page == old.page && (self.page == updated || self.y == old.y)
    }
}

pub fn placements(pages: &[Vec<(usize, f64)>]) -> impl Iterator<Item = Placement> + '_ {
    pages
        .iter()
        .enumerate()
        .flat_map(|(page, rows)| rows.iter().map(move |&(_, y)| Placement { page, y }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::geom::Rect;

    #[test]
    fn only_overlapping_columns_consume_vertical_space() {
        let row = |x, top, bottom| {
            let mut ink = Profile::new(1., 0.);
            ink.include(Rect::new(x, top, x + 4., bottom));
            SystemBlock {
                top: 0.,
                bottom: 10.,
                break_before: false,
                ink: Rc::new(ink),
            }
        };
        let spec = PaginateSpec {
            gap: 4.,
            clearance: 2.,
            spread: None,
        };
        let mut rows = [row(0., 0., 14.), row(12., -3., 10.)];
        assert_eq!(
            paginate(&rows, &spec, |_| (0., 24.)),
            vec![vec![(0, 0.), (1, 14.)]]
        );
        rows[1] = row(0., -3., 10.);
        assert_eq!(
            paginate(&rows, &spec, |_| (0., 29.)),
            vec![vec![(0, 0.), (1, 19.)]]
        );
        assert_eq!(
            paginate(&rows, &spec, |_| (0., 24.)),
            vec![vec![(0, 0.)], vec![(1, 3.)]]
        );
    }
}
