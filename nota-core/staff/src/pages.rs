//! 根据谱面的字形和文字轮廓叠放上方记号，分配页眉页脚与谱行。
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

mod reflow;
pub use reflow::PagePlan;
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
use nota_scene::scene::{index::subtree_ink, Dialect, Identity, IdentityKind, Node};
use nota_scene::text::Font;

// -----------------------------------------------------------------------
// M5: 分页+标题块（paoSingleScore 的 getFrames/flowLayout/drawFrames 移植）

pub const PAGE_HEIGHT_FALLBACK: f64 = 1870.0;
const FRAME_GAP: f64 = 20.0;
const TITLE_OFFSET: f64 = 170.0; // hh(150) + 20
/// 自动铺排：标题块最低一行的基线到首行谱内容顶的余量
const TITLE_GAP: f64 = 30.0;
/// 页眉墨迹底到首行谱内容顶的最小净空：页眉不得压到首行，带坐标的谱也算（005 的作曲行原先压在首行和弦上）。
/// 页脚同用这道空：本页内容只排到页脚墨迹顶之上这么远（`ContentLimit`）。
const HEADER_GAP: f64 = 12.0;

struct FrameItem {
    group: Node,
    system: SysId,
    top_y: f64,
    height: f64,
    music_y_offset: f64,
    /// `score.credits` 的下标
    credits: Vec<usize>,
}

#[derive(Clone, Copy, Debug)]
struct LayoutFrame {
    height: f64,
    ypos: f64,
    new_page: bool,
}

fn get_frames(score: &StaffLayout, plan: &PagePlan) -> Vec<FrameItem> {
    (0..score.systems.len())
        .map(|i| {
            let system = SysId(i);
            if let Some(page) = plan.updated {
                let old = &plan.frames[i];
                if old.page != page {
                    return FrameItem {
                        group: Node::group(), system, top_y: old.top, height: old.height,
                        music_y_offset: 0., credits: Vec::new(),
                    };
                }
            }
            let group = draw_system(score, system);
            // 保留谱表净空，再纳入跨小节的房号线、文字等实际伸出谱组的部分。
            let [mut top_y, mut bottom_y] = score.sys_get_y_bound(system);
            if let Some(ink) = subtree_ink(&group, Dialect::Mixed, &score.env()) {
                top_y = top_y.max(-ink.top);
                bottom_y = bottom_y.min(-ink.bottom);
            }
            FrameItem { group, system, top_y, height: top_y - bottom_y, music_y_offset: 0.0, credits: Vec::new() }
        })
        .collect()
}

/// `page_starts`：写明了换页的系统，到它必换页
fn flow_layout(items: &[FrameItem], ph: f64, page_starts: &[SysId]) -> Vec<LayoutFrame> {
    let mut result = Vec::new();
    let mut ypos = 0.0;
    let mut last_mrg: f64 = 0.0;
    for (i, frm) in items.iter().enumerate() {
        let mrg = js::max(last_mrg, FRAME_GAP);
        let bot = ypos + frm.height;
        let np = i == 0 || bot + mrg > ph || page_starts.contains(&frm.system);
        let mut lf = LayoutFrame { height: frm.height, ypos: 0.0, new_page: np };
        if np {
            ypos = 0.0;
        } else {
            ypos += mrg;
        }
        lf.ypos = ypos;
        ypos += frm.height;
        last_mrg = FRAME_GAP;
        result.push(lf);
    }
    result
}

struct HeadLine {
    tf: Node,
    x: f64,
    y: f64,
    ink_top: f64,
    ink_bottom: f64,
}

/// 每页内容（从上边距量）最多能排多深（`contentLimit`，按页缓存）。
/// 页脚虽不占版面（照原坐标画、不让位），**装页时要让开**：Sibelius 的页脚常在下边距线以上，
/// 这一页内容只排到页脚墨迹顶之上 `HEADER_GAP`，不然末行下方的力度压在页脚上（八段锦扬琴第 1 页 m30 的 *mf*）。
struct ContentLimit {
    footers: Vec<usize>,
    page_height: f64,
    cache: Vec<(f64, f64)>,
}

impl ContentLimit {
    fn get(&mut self, score: &StaffLayout, page: f64) -> f64 {
        if let Some(&(_, v)) = self.cache.iter().find(|(p, _)| *p == page) {
            return v;
        }
        let d = &score.defaults;
        let full = self.page_height - d.top_margin - d.bottom_margin;
        let own: Vec<&ScoreCredit> =
            self.footers.iter().map(|&c| &score.credits[c]).filter(|c| c.page == page).collect();
        let lines = if !own.is_empty() {
            header_lines(score, &own, d.top_margin, self.page_height, d.page_width, true)
        } else {
            Vec::new()
        };
        let top = js_min_of(lines.iter().map(|h| h.y + h.ink_top));
        let v = if top.is_finite() { js::min(full, top - d.top_margin - HEADER_GAP) } else { full };
        self.cache.push((page, v));
        v
    }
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

/// `StaffPages.placed` 的一条
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub sys: SysId,
    /// 第几页（0 基）。首帧必开新页，所以不会是「还没开页」
    pub page: usize,
    pub top: f64,
}

/// 一份已读入的 `StaffLayout` 排成页（`mixed` = 混排叠简谱层）。长图会改写 `score.defaults.page_height`。
/// 回各页根节点与各系统落在哪页、页内 top
pub fn layout_staff_pages(
    score: &mut StaffLayout, mixed: bool, index: &nota_score::Index, plan: &mut PagePlan,
) -> (Vec<Node>, Vec<Placed>) {
    place_above_staff(score, mixed);
    plan.prepare(score, index);
    let result = paginate(score, plan);
    plan.save(score);
    result
}

fn paginate(score: &mut StaffLayout, plan: &mut PagePlan) -> (Vec<Node>, Vec<Placed>) {
    let mut items = get_frames(score, plan);
    // 首行稍后会叠加标题高度，缓存原始行高，避免在复用时累积舍入误差。
    let first_height = items.first().map_or(0., |item| item.height);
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
            TITLE_OFFSET
        };
        let crs: Vec<&ScoreCredit> = items[0].credits.iter().map(|&i| &score.credits[i]).collect();
        let heads = header_lines(score, &crs, d.top_margin, d.page_height, d.page_width, false);
        // 页眉不得压到首行：量页眉墨迹底，带坐标的谱也算（源谱版面档首行只让开页眉墨迹）
        if !heads.is_empty() {
            offset = js::max(offset, js_max_of(heads.iter().map(|h| h.y + h.ink_bottom)) - d.top_margin + HEADER_GAP);
        }
        items[0].music_y_offset = offset;
        items[0].height += offset;
    }
    let mut page_height = score.defaults.page_height;
    let mut limit = ContentLimit { footers: footers.clone(), page_height, cache: Vec::new() };
    let layout = {
        let ph = if score.long_image {
            f64::INFINITY
        } else {
            let mut fpages: Vec<f64> = Vec::new();
            for &c in &footers {
                let p = score.credits[c].page;
                if !fpages.iter().any(|x| *x == p || (x.is_nan() && p.is_nan())) {
                    fpages.push(p);
                }
            }
            let mut vals: Vec<f64> = fpages.into_iter().map(|p| limit.get(score, p)).collect();
            vals.push(limit.get(score, -1.0));
            js_min_of(vals)
        };
        let starts: Vec<SysId> = if score.pages.len() > 1 {
            score.pages.iter().skip(1).filter_map(|pg| pg.systems.first().copied()).collect()
        } else {
            Vec::new()
        };
        flow_layout(&items, ph, &starts)
    };
    if score.long_image {
        let d = &score.defaults;
        let content_h = layout.last().map_or(0.0, |l| l.ypos + l.height);
        let h = js::max(content_h + d.top_margin + d.bottom_margin, d.top_margin + d.bottom_margin + TITLE_OFFSET);
        for c in &mut score.credits {
            c.y += h - page_height;
        }
        page_height = h;
        score.defaults.page_height = h;
    }
    let d = score.defaults.clone();
    let mut page_no: isize = -1;
    let placed: Vec<Placed> = items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            if layout[i].new_page {
                page_no += 1;
            }
            Placed {
                sys: it.system,
                page: page_no.max(0) as usize,
                top: d.top_margin + layout[i].ypos + it.top_y + it.music_y_offset,
            }
        })
        .collect();
    // 仍为全谱重新装页。谱行挤到下一页或提前回流时，不允许把占位组交给输出层。
    if plan.updated.is_some() && placed.iter().zip(&plan.frames).any(|(p, f)| p.page != f.page) {
        plan.updated = None;
        return paginate(score, plan);
    }
    if plan.enabled {
        plan.frames = items.iter().zip(&placed).map(|(item, pos)| reflow::Frame {
            first: score.measures[score[pos.sys].first_measure].ordinal,
            page: pos.page,
            top: item.top_y,
            height: if pos.sys.0 == 0 { first_height } else { item.height },
        }).collect();
    }
    let pages = draw_frames(score, items, &layout, d.left_margin, d.top_margin, page_height, d.page_width, &footers);
    (pages, placed)
}
