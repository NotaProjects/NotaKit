//! 渲染只接收 NotaScore。格式解析和编辑会话由调用方负责。
use nota_engrave::Fragment;
use nota_scene::{scene::smufl::MetaData, text::MeasureCtx, Env};
use std::sync::LazyLock;

mod fonts;
mod measure;
use nota_score::{notation_width_pt, Flow, Result};
use std::borrow::Cow;
pub use nota_score::{NotaScore, View};
pub use nota_score::performance;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Pagination {
    #[default]
    Source,
    Continuous,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RenderOptions {
    /// 可用宽度（pt）。谱内的印刷宽度优先。
    pub width: f64,
    pub column_width_mm: Option<f64>,
    #[serde(deserialize_with = "deserialize_mode")]
    pub mode: Option<View>,
    pub pagination: Pagination,
    pub embed_fonts: bool,
    pub show_header: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            width: 480.,
            column_width_mm: None,
            mode: None,
            pagination: Pagination::Source,
            embed_fonts: true,
            show_header: true,
        }
    }
}

fn deserialize_mode<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Option<View>, D::Error> {
    Option::<String>::deserialize(d)?
        .as_deref()
        .map(parse_mode)
        .transpose()
        .map_err(serde::de::Error::custom)
}

fn parse_mode(mode: &str) -> Result<View> {
    match mode {
        "staff" => Ok(View::Staff),
        "jianpu" => Ok(View::Jianpu),
        "mixed" => Ok(View::Mixed),
        "single" => Ok(View::Single),
        _ => Err("无效的谱式".into()),
    }
}

impl RenderOptions {
    pub fn with_mode(mut self, mode: &str) -> Result<Self> {
        self.mode = Some(parse_mode(mode)?);
        Ok(self)
    }

    fn effective_score(self, score: &NotaScore) -> Result<Cow<'_, NotaScore>> {
        // 宿主的临时显示选项共用一份副本，原谱和历史保持不变。
        let mut effective = Cow::Borrowed(score);
        if !self.show_header && score.header_visible() {
            effective.to_mut().print.hide.push("header".into());
        }
        if let Some(mm) = self.column_width_mm {
            let width = format!("{mm}mm");
            if score.print.width.as_ref() != Some(&width) {
                effective.to_mut().print.width = Some(width);
            }
        }
        if self.pagination == Pagination::Continuous {
            if score.print.paper.is_some() {
                let print = &mut effective.to_mut().print;
                print.paper = None;
                print.landscape = false;
                print.margins = None;
            }
            if let Ok(music) = score.music() {
                for (i, boundary) in music.boundaries.iter().enumerate() {
                    if boundary.flow == Flow::Page {
                        effective.to_mut().music_mut()?.boundaries[i].flow = Flow::Line;
                    }
                }
            }
        }
        Ok(effective)
    }
}

/// 无浏览器渲染。字形信息只读共享，每次排版单独缓存文字度量。
pub fn render_svg(score: &NotaScore, options: RenderOptions) -> Result<String> {
    static META: LazyLock<MetaData> = LazyLock::new(|| {
        MetaData::from_json(include_str!("../../scene/assets/bravura_metadata.json"))
            .expect("内置 Bravura 字形信息无效")
    });
    let mc = MeasureCtx::new(&measure::BundledFonts);
    let env = Env {
        mc: &mc,
        meta: Some(&META),
    };
    let mut svg = render(score, options, &env)?.fragment.svg;
    if options.embed_fonts {
        fonts::embed(&mut svg);
    }
    Ok(svg)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    #[serde(flatten)]
    pub fragment: Fragment,
    pub available_width_pt: f64,
}

pub fn render(score: &NotaScore, options: RenderOptions, env: &Env) -> Result<Layout> {
    if !options.width.is_finite() || options.width <= 0. {
        return Err("排版宽度应为正数".into());
    }
    let effective = options.effective_score(score)?;
    let score = effective.as_ref();
    let exact = score.validated_timing()?;
    let view = match options.mode.unwrap_or(score.view) {
        View::Staff => "staff",
        View::Jianpu => "original",
        View::Single => "single",
        View::Mixed => "mixed",
    };
    let fixed = score.print.width_pt()?;
    let sheet = nota_layout::sheet(score)?;
    let available_width_pt = match &sheet {
        Some(page) => page.width - page.margins[1] - page.margins[3],
        None => fixed.unwrap_or(options.width),
    };
    let width = notation_width_pt(available_width_pt)?;
    let (pages, scale) = nota_layout::layout(score, &exact, view, width, env)?;
    let fragment = if let Some(s) = sheet {
        nota_engrave::render_sheets(pages, scale, env, s.name, s.width, s.height, s.margins)?
    } else {
        nota_engrave::render(pages, scale, env, fixed)?
    };
    Ok(Layout {
        fragment,
        available_width_pt,
    })
}
