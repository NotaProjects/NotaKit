//! NotaScore→谱行几何→场景。自动分行仅追加断点，原谱和记谱数据全程借用。
pub mod barline;
pub mod brace;
pub mod ctx;
pub mod footer;
pub mod header;
pub mod lyric;
mod connectors;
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

pub fn layout_score(
    score: &NotaScore,
    timing: &Timing,
    notation: &Notation,
    cfg: &JianpuConfig,
    env: &Env,
) -> Result<JianpuLayout> {
    let reader = Reader::new(score, timing, notation, &cfg.overrides.spaces)?;
    let mut m = grid_of(&cfg.style, cfg.page, env.mc);
    m.overrides = cfg.overrides.clone();
    m.overrides.room = cfg.annotation_room.clone();
    reader.overrides(&mut m.overrides);
    let plan = nota_projection::phrase::LinePlan::new(score.print.lines, score.music()?, &notation.index, timing);
    let mut indented = false;
    loop {
        let hm = HeaderInk { m: &m, env };
        let ink = Ink::new(&m, env);
        let mut doc = reader.read(&BTreeSet::new())?;
        let breaks = reflow(&doc.songs[0], &m, &ink, &plan);
        if !breaks.is_empty() {
            doc = reader.read(&breaks)?;
        }
        let heads = [place_header(&doc.songs[0].metadata, &m, &hm)];
        let placed = layout_document(&doc.songs, &m, &[heads[0].bottom], &ink, &[0.0], false);
        let mut c = Ctx {
            m: &m,
            env,
            doc: &doc,
            placed: &placed,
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
        let mut left = m.page.margin.left;
        for p in &placed.pages {
            let brace = if p.groups.iter().any(|g| g.has_brace) {
                m.ink.note_height * 2.2 * 0.115 / 2.0
            } else {
                0.
            };
            left = min(left, system_left(&c, p) - brace);
        }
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
        let mut pages = Vec::new();
        for (i, pg) in placed.pages.iter().enumerate() {
            let mut root = paint_page(&mut c, pg, i);
            root.shift(c.page_shift_x, 0.);
            update(&mut root, env).map_err(|e| e.0)?;
            nota_scene::jpnumber::fill_number_cx(&mut root, env);
            pages.push(root);
        }
        return Ok(JianpuLayout {
            pages,
            width: c.page_width,
            height: c.page_height,
        });
    }
}
