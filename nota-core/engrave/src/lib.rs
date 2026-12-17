//! 裁切、合并谱页并生成最终 SVG。命中表对最终场景生成，坐标与 SVG 完全一致。
use nota_scene::scene::index::{page_hits_geom, Hit};
use nota_scene::scene::{IdentityKind, Node, Page};
use nota_scene::Env;
use serde::Serialize;

use nota_scene::scene::svg;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fragment {
    pub svg: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hits: Vec<Hit>,
    pt_per_unit: f64,
    required_width_pt: f64,
    pages: Vec<f64>,
}

impl Fragment {
    /// 裁切仍需墨迹范围，纯展示无需把命中表传给浏览器。
    pub fn discard_hits(&mut self) {
        self.hits.clear();
    }
}

fn check_scale(scale: f64) -> Result<(), &'static str> {
    if !scale.is_finite() || scale <= 0. || !(4. / scale).is_finite() {
        return Err("谱面缩放比例无效");
    }
    Ok(())
}

/// 保留整张纸的空白，先平移各页，再统一计算命中坐标。
pub fn render_sheets(
    mut pages: Vec<Page>, scale: f64, env: &Env, paper: &str, width: f64, height: f64, margins: [f64; 4],
) -> Result<Fragment, &'static str> {
    check_scale(scale)?;
    let [top_margin, _, _, left] = margins;
    let mut root = Node::group();
    let mut starts = Vec::new();
    let mut required: f64 = 0.;
    for page in &mut pages {
        let Some(ink) = page_hits_geom(page, env).1 else { continue };
        let Some(mut node) = page.root.take() else { continue };
        let top = starts.len() as f64 * height / scale;
        let extent = (ink.right - ink.left) * scale;
        if extent > width || (ink.bottom - ink.top) * scale + top_margin > height {
            return Err("单组谱表超出纸张，请减小线距或调整分行");
        }
        required = required.max(extent);
        starts.push(top);
        // 谱行已按版心分配，极宽的单组谱表允许伸入右边距，但不能裁掉墨迹。
        let x = left.min(width - extent);
        node.shift(x / scale - ink.left, top + top_margin / scale - ink.top);
        root.push(node);
    }
    let page = pages.first_mut().ok_or("没有可绘制的谱面")?;
    page.root = Some(root);
    let hits = page_hits_geom(page, env).0;
    let total = starts.len() as f64 * height;
    if starts.is_empty() {
        return Err("没有可绘制的谱面");
    }
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" width="{width}pt" height="{total}pt" data-paper="{paper}">"#,
        width / scale, total / scale
    );
    svg::draw(page, &mut svg);
    svg.push_str("</svg>");
    Ok(Fragment { svg, hits, pt_per_unit: scale, required_width_pt: required, pages: starts })
}

pub fn render(mut pages: Vec<Page>, scale: f64, env: &Env, width: Option<f64>) -> Result<Fragment, &'static str> {
    check_scale(scale)?;
    if pages.is_empty() {
        return Err("没有可绘制的谱面");
    }
    let pad = 4.0 / scale;
    let mut starts = vec![0.0];
    if pages.len() > 1 {
        let mut root = Node::group();
        let mut top = 0.0;
        for (i, page) in pages.iter_mut().enumerate() {
            let Some(ink) = page_hits_geom(page, env).1 else {
                continue;
            };
            if i > 0 {
                starts.push(top);
            }
            if let Some(mut node) = page.root.take() {
                node.shift(0.0, top + pad - ink.top);
                root.push(node);
                top += ink.bottom - ink.top + pad * 2.0;
            }
        }
        pages[0].root = Some(root);
    }
    let page = &pages[0];
    let (hits, ink) = page_hits_geom(page, env);
    let ink = ink.ok_or("没有可绘制的谱面")?;
    let x = (ink.left - pad).floor();
    // 独立符号以行框中轴对齐。保留统一的文字基线，超出行框的谱号和长符干按墨迹扩展。
    let (y, bottom) = if hits.first().and_then(|h| h.id.as_ref()).is_some_and(|id| id.kind == IdentityKind::Symbol) {
        let half = page.h / 2.;
        ((ink.top - 1.).min(-half), (ink.bottom + 1.).max(half))
    } else {
        ((ink.top - pad).floor(), (ink.bottom + pad).ceil())
    };
    let required = (ink.right + pad).ceil() - x;
    let w = required.max(width.unwrap_or_default() / scale);
    let h = bottom - y;
    starts[0] = y;
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" width="{}pt" height="{}pt">"#,
        w * scale,
        h * scale
    );
    svg::draw(page, &mut svg);
    svg.push_str("</svg>");
    Ok(Fragment {
        svg,
        hits,
        pt_per_unit: scale,
        required_width_pt: required * scale,
        pages: starts,
    })
}
