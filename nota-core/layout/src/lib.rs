//! 三种谱面共享 NotaScore、精确拍位与记谱推导，按视图构造几何。
use nota_jianpu::compose::{layout_score, JianpuConfig};
use nota_jianpu::grid::GridPage;
use nota_scene::scene::build::freeze;
use nota_scene::scene::{Dialect, Page};
use nota_scene::style::cascade::ctx;
use nota_scene::style::jianpu::jianpu_style_of;
use nota_scene::style::staff::{staff_options_of, StaffPage};
use nota_scene::style::themes::{compute_style_for_paper, theme, ThemeId};
use nota_scene::Env;
use nota_score::{Body, Flow, NotaScore, Timing};
use nota_staff::{pages, read};
mod decorations;
mod pickup;

mod annotations;
mod barlines;
mod marks;
mod fonts;
mod slides;
mod techniques;
mod symbols;
pub use annotations::Extras;

// 浏览器在创建引擎前注册同一份字库，避免量字时命中设备的同名字体。
const SCORE_FONT: &str = "NotaTinos, serif";

/// 单位为 pt。分行、分页与最终画布共用同一组纸张尺寸。
pub fn sheet(score: &NotaScore) -> Result<Option<nota_score::PageSize>, String> {
    if matches!(score.body, Body::Symbols(_)) {
        return Ok(None);
    }
    let pt = |mm: f64| mm * 72. / 25.4;
    Ok(score.print.page_mm()?.map(|page| nota_score::PageSize {
        width: pt(page.width),
        height: pt(page.height),
        margins: page.margins.map(pt),
        ..page
    }))
}

#[derive(Default)]
pub struct PagePlan {
    pub lines: nota_scene::incremental::PagePlan,
    numeric: nota_jianpu::compose::NumericCache,
}

pub fn layout(
    score: &NotaScore, timing: &Timing, view: &str, width: f64, env: &Env,
) -> Result<(Vec<Page>, f64), String> {
    layout_pages(score, timing, score.event_index()?, view, width, env, &mut PagePlan::default())
}

pub fn layout_pages<'a>(
    score: &'a NotaScore,
    timing: &Timing,
    mut index: nota_score::Index<'a>,
    view: &str,
    width: f64,
    env: &Env,
    plan: &mut PagePlan,
) -> Result<(Vec<Page>, f64), String> {
    if !width.is_finite() || width <= 0.0 {
        return Err("无效的谱面宽度".into());
    }
    if let Body::Symbols(list) = &score.body {
        return Ok((vec![symbols::compose(list, env)?], 1.));
    }
    let (notation, ordinary) = loop {
        let mut bars = plan.lines.prepare(score, &index)?;
        if view == "original" && plan.lines.updated.is_some() {
            // 简谱按手动断点之间的整段打包列宽。测量范围可以大于实际重绘范围。
            let music = score.music()?;
            bars = plan.lines.bars.clone();
            while bars.start > 0 && music.boundaries[bars.start].flow == Flow::Auto { bars.start -= 1; }
            while bars.end < music.measures.len() && music.boundaries[bars.end].flow == Flow::Auto { bars.end += 1; }
            plan.lines.geometry = bars.clone();
        }
        let notation = nota_notation::derive_indexed(score, timing, index, bars)?;
        if let Some(result) = compose(score, timing, &notation, view, width, env, plan)? {
            break (notation, result);
        }
        // 局部试排发现换行或换页，保留只读索引，用完整几何再排一次。
        index = notation.index;
    };
    let Some((projected, fragments)) = pickup::project(score, timing, &ordinary.0) else {
        return Ok(ordinary);
    };
    let time = nota_score::timing(&projected)?;
    let mut display = nota_notation::derive(&projected, &time)?;
    // 延续原谱的变音状态与编号。续行不会生成新的逻辑小节。
    display.notes.extend(notation.notes);
    for (i, &source) in fragments.source.iter().enumerate() {
        display.numbers[i] = if i > 0 && fragments.source[i-1] == source && notation.numbers[source].always {
            Default::default()
        } else { notation.numbers[source].clone() };
    }
    let mut full = PagePlan::default();
    full.lines.prepare(&projected, &display.index)?;
    let (mut pages, scale) = compose(&projected, &time, &display, view, width, env, &mut full)?
        .ok_or("无法完成弱起分行")?;
    for page in &mut pages {
        if let Some(root) = &mut page.root { fragments.restore(root); }
    }
    Ok((pages, scale))
}

fn compose(
    score: &NotaScore,
    timing: &Timing,
    notation: &nota_notation::Notation,
    view: &str,
    width: f64,
    env: &Env,
    plan: &mut PagePlan,
) -> Result<Option<(Vec<Page>, f64)>, String> {
    let height = sheet(score)?.map(|s| s.height - s.margins[0] - s.margins[2]);
    let music = score.music()?;
    let extras = Extras::collect(music, notation)?;
    let gap = score.print.line_gap_mm()?;
    let (roots, dialect, w, h, scale) = match view {
        "original" => {
            let sheet = compute_style_for_paper(
                &[theme(ThemeId::Print)],
                &ctx(&[("mode", "original".into()), ("engine", "jianpu".into())]),
            );
            // 短谱的留白由 SVG 出口统一控制。印刷主题左右各 50 pt 会挤压窄栏歌词。
            let mut style = jianpu_style_of(&sheet, env.mc)?;
            style.font.note.family = SCORE_FONT.into();
            style.font.text.family = SCORE_FONT.into();
            style.font.lyric.family = SCORE_FONT.into();
            style.look.note_bold = true;
            style.page.margin.left = 0.;
            style.page.margin.right = 0.;
            // 7 mm 的默认五线谱表高相当于 1.75 mm 线距，显式线距同比缩放数字。
            let scale = gap.map_or(1., |mm| mm / 1.75);
            fonts::jianpu(&score.print, &mut style, scale);
            let name_font = style.font.text.at(style.size.note * 0.75);
            style.page.margin.left = music.parts.iter().filter(|p| !p.name.is_empty())
                .map(|p| name_font.measure_text(env.mc,&p.name) + style.size.note * 2.5)
                .fold(0., f64::max).min(width / scale * 0.35);
            let cfg = JianpuConfig {
                overrides: nota_jianpu::grid::NoteOverrides {
                    spaces: extras
                        .points()
                        .into_iter()
                        .map(|(id, w)| (id, w / scale))
                        .collect(),
                    ..Default::default()
                },
                style,
                annotation_room: extras.room(view),
                page: GridPage {
                    width: width / scale,
                    height: height.map_or(100_000., |h| h / scale),
                    continuous: height.is_none() && !music.boundaries.iter().any(|b| b.flow == Flow::Page),
                },
            };
            let Some(result) = layout_score(score, timing, notation, &cfg, env, &mut plan.lines, &mut plan.numeric)? else {
                return Ok(None);
            };
            (
                result.pages,
                Dialect::Jianpu,
                result.width,
                result.height,
                scale,
            )
        }
        "staff" | "single" | "mixed" => {
            let mut options = staff_options_of(None);
            options.word_font = SCORE_FONT.into();
            options.hide_bar_number = score.print.bar_numbers == nota_score::BarNumbers::Off;
            options.hidden = score.print.hide.clone();
            if view == "single" {
                options.single_line = true;
                options.hidden.extend(["key", "clef"].map(String::from));
            }
            if view == "staff"
                && score.print.width.is_some()
                && music.measures.is_empty()
                && music.key == "C"
                && music.meter == nota_score::Meter::None
                && music.staves().all(|s| s.clef == nota_score::Clef::Treble)
            {
                options
                    .hidden
                    .extend(["key", "clef", "time", "barlines"].map(String::from));
            }
            options.spaces = extras.points();
            options.annotation_room = extras.room(view);
            if view == "mixed" {
                options.jianpu_font.family = SCORE_FONT.into();
                options.jianpu_font.bold = true;
            }
            options.staff_size_mm = gap.map(|mm| mm * 4.0);
            options.page = Some(StaffPage {
                width_pt: width,
                height_pt: height,
                margins_pt: Some(vec![0.0; 4]),
                r#override: Some(true),
            });
            let meta = env.meta.ok_or("缺少 SMuFL 元数据")?;
            let mut score = read::layout_score(
                score,
                timing,
                notation,
                options,
                meta,
                env.mc,
                view == "mixed",
                &mut plan.lines,
            )?;
            let Some(roots) = pages::layout_staff_pages(&mut score, view == "mixed", &mut plan.lines) else {
                return Ok(None);
            };
            (
                roots,
                Dialect::Mixed,
                score.defaults.page_width,
                score.defaults.page_height,
                score.scaling,
            )
        }
        _ => return Err("未知的谱面类型".into()),
    };
    let dashed = barlines::DashedBars::new(music);
    let pages = roots
        .into_iter()
        .enumerate()
        .map(|(i, mut root)| {
            if plan.lines.updated.is_some_and(|page| i != page) {
                return Page { dialect, cls: String::new(), w, h, root: None };
            }
            dashed.apply(&mut root);
            freeze(&mut root, env);
            let mut page = Page {
                dialect: dialect.clone(),
                cls: String::new(),
                w,
                h,
                root: Some(root),
            };
            extras.apply(&mut page, view, env);
            page
        })
        .collect();
    Ok(Some((pages, scale)))
}
