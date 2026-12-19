//! NotaScore→谱行几何→场景。自动分行仅追加断点，原谱和记谱数据全程借用。
pub mod barline;
pub mod brace;
mod connectors;
pub mod ctx;
pub mod footer;
pub mod header;
pub mod lyric;
pub mod marks;
pub mod note;
pub mod page;

use crate::grid::{grid_of, note_font, GridPage, NoteOverrides};
use crate::ink::Ink;
use crate::notation::Reader;
use crate::place::header::place_header;
use crate::place::reflow::reflow;
use crate::place::song::layout_document;
use crate::util::{max, min};
use nota_notation::Notation;
use nota_scene::scene::{build::update, Node};
use nota_scene::style::jianpustyle::JianpuStyle;
use nota_scene::Env;
use nota_score::{NotaScore, Result, Timing};
use std::collections::{BTreeSet, HashMap};

use ctx::Ctx;
use header::HeaderInk;
use page::{paint_page, system_left};

pub struct JianpuConfig {
    pub overrides: NoteOverrides,
    pub style: JianpuStyle,
    pub page: GridPage,
    pub annotation_room: HashMap<u32, [f64; 2]>,
}

pub struct JianpuLayout {
    pub pages: Vec<Node>,
    pub width: f64,
    pub height: f64,
}

#[derive(Default)]
pub struct NumericCache {
    widths: crate::place::reflow::Widths,
    breaks: BTreeSet<usize>,
    raw: Vec<std::rc::Rc<crate::view::LGroup>>,
    pub(crate) rows: Vec<crate::place::song::Row>,
    pub(crate) positions: Vec<nota_projection::vertical::Placement>,
    pub(crate) has_lyrics: bool,
    indent: Option<f64>,
    left_edge: f64,
}

pub fn layout_score(
    score: &NotaScore,
    timing: &Timing,
    notation: &Notation,
    cfg: &JianpuConfig,
    env: &Env,
    lines: &mut nota_scene::incremental::PagePlan,
    cache: &mut NumericCache,
) -> Result<Option<JianpuLayout>> {
    let reader = Reader::new(score, timing, notation, &cfg.overrides.spaces)?;
    let mut m = grid_of(&cfg.style, cfg.page, env.mc);
    m.overrides = cfg.overrides.clone();
    m.overrides.room = cfg.annotation_room.clone();
    reader.overrides(&mut m.overrides);
    let plan = nota_projection::phrase::LinePlan::new(
        score.print.lines,
        score.music()?,
        &notation.index,
        timing,
    );
    let partial = lines.updated.is_some();
    let mut indented = false;
    if partial {
        if let Some(left) = cache.indent {
            m.page.margin.left = left;
            indented = true;
        }
    }
    loop {
        let hm = HeaderInk { m: &m, env };
        let ink = Ink::new(&m, env);
        if !partial {
            *cache = NumericCache::default();
            cache.has_lyrics = score
                .music()?
                .marks
                .iter()
                .any(|m| matches!(m.kind, nota_score::MarkKind::Lyric { .. }));
            cache.indent = indented.then_some(m.page.margin.left);
        }
        let mut doc = reader.read(&BTreeSet::new(), lines.geometry.clone(), &[])?;
        let breaks = reflow(&mut cache.widths, &doc.songs[0], &m, &ink, &plan);
        if partial && breaks != cache.breaks {
            return Ok(None);
        }
        if partial || !breaks.is_empty() {
            doc = reader.read(&breaks, lines.bars.clone(), &cache.raw)?;
        }
        if lines.enabled {
            cache.breaks = breaks;
            cache.raw = doc.songs[0]
                .pages
                .iter()
                .flat_map(|p| p.groups.iter().cloned())
                .collect();
            if partial && !lines.same_lines(cache.raw.iter().map(|g| g.first)) {
                return Ok(None);
            }
        }
        let heads = [place_header(&doc.songs[0].metadata, &m, &hm)];
        let mut c = Ctx {
            m: &m,
            env,
            doc: &doc,
            digit_font: note_font(&m.style, m.style.size.note),
            band: None,
            band_origin: (0.0, 0.0),
            page_width: m.page.width,
            page_height: m.page.height,
            page_shift_x: 0.0,
            ink: m.style.page.color,
            lyric_ink: m.style.page.color,
            slide: false,
            pass: None,
            slot: None,
            heads: &heads,
            foot: None,
        };
        // 按谱组原点绘制一次，分页后复用节点，仅平移到最终位置。
        let mut prepared = Vec::new();
        let empty = crate::model::PlacedPage::default();
        let Some(placed) = layout_document(
            lines,
            cache,
            &doc.songs,
            &m,
            &[heads[0].bottom],
            &ink,
            &[0.0],
            false,
            |group| {
                let sys = page::paint_group(&mut c, group, &empty, 0);
                let profile = nota_scene::scene::index::system_profile(
                    &sys,
                    nota_scene::scene::Dialect::Jianpu,
                    env,
                    m.ink.note_height * 0.25,
                    0.,
                );
                prepared.push((sys, group.text_y));
                profile
            },
        ) else {
            return Ok(None);
        };
        let mut fresh = prepared.into_iter();
        let prepared: Vec<_> = placed
            .pages
            .iter()
            .flat_map(|p| &p.groups)
            .map(|g| {
                let i = g.group.index;
                if let Some(old) = lines.reusable(i) {
                    let node = lines.cached_group(old);
                    (node, cache.rows[i].group.text_y)
                } else {
                    fresh.next().expect("重排谱行已测量")
                }
            })
            .collect();
        let mut left = m.page.margin.left;
        for p in &placed.pages {
            let brace = if p.groups.iter().any(|g| g.has_brace) {
                m.ink.note_height * 2.2 * 0.115 / 2.0
            } else {
                0.
            };
            left = min(left, system_left(&c, p) - brace);
        }
        // 行首标点和段号可能改变全谱连谱号的缩进。第二遍量到的左缘也要核对，
        // 不能仅在首次增加缩进时检查，否则撤销改字时会保留上次的版心。
        if partial && left != cache.left_edge {
            return Ok(None);
        }
        cache.left_edge = left;
        if !indented && left < m.page.margin.left - 0.01 {
            m.page.margin.left += m.page.margin.left - left;
            indented = true;
            continue;
        }
        if m.page.long_image {
            c.page_height = max(
                m.page.margin.top + m.page.first_system_top,
                placed.content_bottom + m.ink.note_height + m.page.margin.bottom,
            );
            let span = m.page.margin.left + placed.content_right + m.ink.note_height * 0.6 - left;
            c.page_width = max(m.page.width, span);
            c.page_shift_x = (c.page_width - span) / 2. - left;
        }
        if lines
            .store(score, &cache.positions, |i| {
                (
                    cache.raw[i].first,
                    cache.rows[i].block.clone(),
                    prepared[i].0.clone(),
                )
            })
            .is_none()
        {
            return Ok(None);
        }
        let mut prepared = prepared.into_iter();
        let mut pages = Vec::new();
        for (i, pg) in placed.pages.iter().enumerate() {
            if lines.updated.is_some_and(|page| page != i) {
                for _ in &pg.groups {
                    prepared.next();
                }
                pages.push(Node::group());
                continue;
            }
            let mut root = paint_page(&mut c, pg, i, &mut prepared);
            root.shift(c.page_shift_x, 0.);
            update(&mut root, env).map_err(|e| e.0)?;
            nota_scene::jpnumber::fill_number_cx(&mut root, env);
            pages.push(root);
        }
        return Ok(Some(JianpuLayout {
            pages,
            width: c.page_width,
            height: c.page_height,
        }));
    }
}
