//! 根据谱面的字形和文字轮廓叠放上方记号，分配页眉页脚与谱行。
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

pub use nota_scene::incremental::PagePlan;
mod upper;
use upper::{place_above_staff,stack_marks,HARMONY_STAFF_GAP};
mod marks;
use marks::place_part_above_staff;
mod header;
use header::{draw_frames, header_lines};

use crate::model::{
    js_max_of, js_min_of, Lcr, MarkLane, MeasId, Notation, PartId, ScoreCredit, StaffLayout, SysId, TextId,
};
use crate::pass::auto_staff_distances;
use crate::render::{draw_system, ending_place};
use crate::tick::Fraction;
use nota_projection::base::geom::Matrix33;
use nota_projection::base::js;
use nota_projection::pagemeta::header_role_of_credit;
use nota_scene::header::header_role_font;
use nota_scene::scene::{index::system_profile, Dialect, Identity, IdentityKind, Node};
use nota_scene::text::Font;
use nota_projection::vertical::{paginate, placements, PaginateSpec, Placement, SystemBlock};
use std::rc::Rc;

pub const PAGE_HEIGHT_FALLBACK: f64 = 1870.0;
const FRAME_GAP: f64 = 20.0;
const TITLE_OFFSET: f64 = 170.0; // hh(150) + 20
/// 自动铺排：标题块最低一行的基线到首行谱内容顶的余量
const TITLE_GAP: f64 = 30.0;
/// 页眉墨迹底到首行谱内容顶的最小净空：页眉不得压到首行，带坐标的谱也算（005 的作曲行原先压在首行和弦上）。
/// 页脚同用这道空：本页内容只排到页脚墨迹顶之上这么远（`content_limit`）。
const HEADER_GAP: f64 = 12.0;

struct FrameItem {
    group: Node,
    system: SysId,
    /// `score.credits` 的下标
    credits: Vec<usize>,
}

fn get_frames(score: &StaffLayout, plan: &PagePlan) -> (Vec<FrameItem>, Vec<SystemBlock>) {
    let starts: std::collections::BTreeSet<_> = score.pages.iter().skip(1)
        .filter_map(|pg| pg.systems.first().map(|s| s.0)).collect();
    (0..score.systems.len()).map(|i| {
        let system = SysId(i);
        let item = |group| FrameItem { group, system, credits: Vec::new() };
        if let Some(old) = plan.reusable(i) {
            let group = plan.cached_group(old);
            return (item(group), old.block.clone());
        }
        let group = draw_system(score, system);
        let [top, bottom] = score.sys_get_y_bound(system);
        // 含缩进的版心坐标，按半个线距采样。谱表坐标向上为正。
        let ink = system_profile(&group, Dialect::Mixed, &score.env(), 5., score[system].left_margin);
        let block = SystemBlock {
            top: -top, bottom: -bottom, break_before: starts.contains(&i), ink: Rc::new(ink),
        };
        (item(group), block)
    }).unzip()
}

struct HeadLine {
    tf: Node,
    x: f64,
    y: f64,
    ink_top: f64,
    ink_bottom: f64,
}

/// 只给本页页脚留空，其他页保留完整版心。
fn content_limit(score: &StaffLayout, footers: &[usize], page: usize) -> f64 {
    let d = &score.defaults;
    let full = d.page_height - d.top_margin - d.bottom_margin;
    let own: Vec<_> = footers.iter().map(|&c| &score.credits[c]).filter(|c| c.page == page as f64).collect();
    if own.is_empty() { return full; }
    let lines = header_lines(score, &own, d.top_margin, d.page_height, d.page_width, true);
    let top = js_min_of(lines.iter().map(|h| h.y + h.ink_top));
    if top.is_finite() { js::min(full, top - d.top_margin - HEADER_GAP) } else { full }
}

/// 页脚 credit：落在页面下四分之一的（`footerCredits`）；整页 credit 全都落在那里的首页不算。回 `score.credits` 的下标。
/// 页脚不当页眉：照原坐标画在它那一页、不让位。以前页脚算进页眉墨迹，首行让到页脚底下，第一页的谱全出了纸（《八段锦》分谱）。
/// 首页整页 credit 都在页底的，是 Sibelius 把标题块压到页底的导出 bug，仍当页眉重排（`header_lines` 的 `reanchor_top`）。
fn footer_credits(credits: &[ScoreCredit], page_height: f64) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let low = |c: &ScoreCredit| c.y < page_height / 4.0;
    let mut pages: Vec<f64> = Vec::new();
    for c in credits {
        if !pages.iter().any(|p| *p == c.page || (p.is_nan() && c.page.is_nan())) {
            pages.push(c.page);
        }
    }
    for p in pages {
        let own: Vec<usize> = (0..credits.len()).filter(|&i| credits[i].page == p).collect();
        if own.iter().all(|&i| low(&credits[i])) && p == 0.0 {
            continue;
        }
        for i in own {
            if low(&credits[i]) && !out.contains(&i) {
                out.push(i);
            }
        }
    }
    out
}

/// 一份已读入的 `StaffLayout` 排成页（`mixed` = 混排叠简谱层）。长图会改写 `score.defaults.page_height`。
/// 分行或分页变化时返回 None，调用者须从原谱重建全部几何。
pub fn layout_staff_pages(
    score: &mut StaffLayout, mixed: bool, plan: &mut PagePlan,
) -> Option<Vec<Node>> {
    if plan.updated.is_some() && !plan.same_lines(score.systems.iter().map(|s| score.measures[s.first_measure].ordinal)) {
        return None;
    }
    place_above_staff(score, mixed);
    let (mut items, blocks) = get_frames(score, plan);
    let mut first_top = 0.;
    let footers: Vec<usize> =
        if score.long_image { Vec::new() } else { footer_credits(&score.credits, score.defaults.page_height) };
    if !items.is_empty() {
        items[0].credits =
            (0..score.credits.len()).filter(|&i| score.credits[i].page == 0.0 && !footers.contains(&i)).collect();
        let d = &score.defaults;
        let lowest = js_min_of(items[0].credits.iter().map(|&i| score.credits[i].y));
        let mut offset = if !items[0].credits.is_empty() {
            js::max(TITLE_OFFSET, d.page_height - lowest - d.top_margin + TITLE_GAP)
        } else {
            // 无谱头时首行使用完整版心，避免预留空标题挤出末页。
            0.
        };
        let crs: Vec<&ScoreCredit> = items[0].credits.iter().map(|&i| &score.credits[i]).collect();
        let heads = header_lines(score, &crs, d.top_margin, d.page_height, d.page_width, false);
        // 页眉不得压到首行：量页眉墨迹底，带坐标的谱也算（源谱版面档首行只让开页眉墨迹）
        if !heads.is_empty() {
            offset = js::max(offset, js_max_of(heads.iter().map(|h| h.y + h.ink_bottom)) - d.top_margin + HEADER_GAP);
        }
        first_top = offset;
    }
    let mut page_height = score.defaults.page_height;
    // 线宽和字形边缘之间留半个线距，正常行距已经满足时保持原位。
    let spec = PaginateSpec { gap: FRAME_GAP, clearance: 5., spread: None };
    let pages = paginate(&blocks, &spec, |i| {
        let bottom = if score.long_image { f64::INFINITY } else { content_limit(score, &footers, i) };
        (if i == 0 { first_top } else { 0. }, bottom)
    });
    let layout: Vec<_> = placements(&pages).collect();
    if score.long_image {
        let d = &score.defaults;
        let content_h = layout.iter().zip(&blocks).map(|(l, b)| l.y + b.end()).fold(0., f64::max);
        let h = js::max(content_h + d.top_margin + d.bottom_margin, d.top_margin + d.bottom_margin + TITLE_OFFSET);
        for c in &mut score.credits {
            c.y += h - page_height;
        }
        page_height = h;
        score.defaults.page_height = h;
    }
    plan.store(score.score, &layout, |i| {
        let first = score.measures[score[items[i].system].first_measure].ordinal;
        (first, blocks[i].clone(), items[i].group.clone())
    })?;
    let d = &score.defaults;
    let pages = draw_frames(score, items, &layout, d.left_margin, d.top_margin, page_height, d.page_width, &footers);
    Some(pages)
}
