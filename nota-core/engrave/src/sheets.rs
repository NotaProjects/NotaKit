//! 分页编辑只缓存尺寸与计数。各页的命中数据由持有屏幕副本的视图保存。
use super::*;
use nota_scene::scene::index::{indexed_page, subtree_ink};

struct Sheet {
    width: f64,
    hits: usize,
    elements: i32,
}

/// 纸张组在整谱中的起始序号。页内图元数量和命中记录数量可以独立变化。
#[derive(Serialize)]
pub(super) struct PageOffset {
    hit: usize,
    el: i32,
}

#[derive(Default)]
pub struct Sheets(Vec<Sheet>);

pub struct Paper<'a> {
    pub name: &'a str,
    pub width: f64,
    pub height: f64,
    pub margins: [f64; 4],
    pub scale: f64,
}

impl Paper<'_> {
    pub(super) fn place(&self, page: &mut Page, env: &Env, index: usize) -> Result<Option<(f64, f64)>, &'static str> {
        let Some(root) = page.root.as_mut() else { return Ok(None) };
        let Some(ink) = subtree_ink(root, page.dialect, env) else { return Ok(None) };
        let [top_margin, _, _, left] = self.margins;
        let extent = (ink.right - ink.left) * self.scale;
        if extent > self.width || (ink.bottom - ink.top) * self.scale + top_margin > self.height {
            return Err("单组谱表超出纸张，请减小线距或调整分行");
        }
        let top = index as f64 * self.height / self.scale;
        // 谱行已按版心分配，极宽的单组谱表允许伸入右边距，但不能裁掉墨迹。
        let x = left.min(self.width - extent);
        root.shift(x / self.scale - ink.left, top + top_margin / self.scale - ink.top);
        Ok(Some((extent, top)))
    }

    pub(super) fn header(&self, count: usize) -> Result<String, &'static str> {
        if count == 0 {
            return Err("没有可绘制的谱面");
        }
        let width = self.width;
        let total = count as f64 * self.height;
        Ok(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" width="{width}pt" height="{total}pt" data-paper="{}">"#,
            width / self.scale,
            total / self.scale,
            self.name
        ))
    }
}

impl Sheets {
    /// 局部更新只返回该页的图元和命中记录，序号仍按完整谱面计算。
    pub fn render(
        &mut self,
        pages: Vec<Page>,
        env: &Env,
        paper: Paper,
        updated: Option<usize>,
    ) -> Result<Fragment, &'static str> {
        let Paper { scale, height, .. } = paper;
        check_scale(scale)?;
        if updated.is_some_and(|i| i >= pages.len() || pages.len() != self.0.len()) {
            return Err("无法匹配上一次排版的谱页");
        }
        if updated.is_none() {
            self.0.clear();
        }
        let mut svg = paper.header(pages.len())?;
        svg.push_str("<g>");
        let mut required: f64 = 0.;
        let mut hits = Vec::new();
        let mut starts = Vec::with_capacity(pages.len());
        let mut page_offsets = Vec::with_capacity(pages.len());
        let mut el = 1; // 包住所有纸张的根组
        let mut hit = 0;
        for (i, mut page) in pages.into_iter().enumerate() {
            starts.push(i as f64 * height / scale);
            page_offsets.push(PageOffset { hit, el });
            if updated.is_none() || updated == Some(i) {
                let (width, _) = paper.place(&mut page, env, i)?.ok_or("没有可绘制的谱面")?;
                let (mut local, elements) = indexed_page(&page, env);
                svg::draw(&page, &mut svg);
                let sheet = Sheet { width, hits: local.len(), elements };
                if updated.is_some() {
                    self.0[i] = sheet;
                } else {
                    self.0.push(sheet);
                }
                for h in &mut local {
                    if h.el >= 0 {
                        h.el += el;
                    }
                    if h.up >= 0 {
                        h.up += hit as i32;
                    }
                }
                hits.append(&mut local);
            }
            let sheet = &self.0[i];
            required = required.max(sheet.width);
            el += sheet.elements;
            hit += sheet.hits;
        }
        svg.push_str("</g></svg>");
        Ok(Fragment { svg, hits, pt_per_unit: scale, required_width_pt: required, pages: starts, page_offsets })
    }
}
