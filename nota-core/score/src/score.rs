use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotaScore {
    pub view: View,
    pub print: Print,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub lyricist: Option<String>,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub credit: Option<String>,
    pub body: Body,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    Music(Music),
    Symbols(Vec<Symbol>),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbol {
    pub id: MarkId,
    pub args: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Print {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fonts: BTreeMap<String, PrintFont>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper: Option<Paper>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub landscape: bool,
    /// 从上边起顺时针，随纸张方向改变的是宽高，页边距始终对应阅读方向。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margins: Option<[String; 4]>,
    pub hide: Vec<String>,
    pub width: Option<String>,
    pub line_gap: Option<String>,
    #[serde(default, skip_serializing_if = "LineMode::is_phrase")]
    pub lines: LineMode,
    #[serde(default, skip_serializing_if = "BarNumbers::is_system")]
    pub bar_numbers: BarNumbers,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarNumbers {
    #[default]
    System,
    Off,
    Every(std::num::NonZeroU16),
}
impl BarNumbers {
    fn is_system(&self) -> bool { *self == Self::System }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineMode {
    Auto,
    #[default]
    Phrase,
    Fixed(std::num::NonZeroU16),
}

impl LineMode {
    fn is_phrase(&self) -> bool {
        *self == Self::Phrase
    }
}
/// 仅保存用户指定的属性。字号用带 pt 的十进制文本，避免写回时改变精度。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintFont {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
}

impl PrintFont {
    pub fn points(&self) -> Option<f64> {
        let number = self.size.as_deref()?.strip_suffix("pt")?;
        if number
            .split('.')
            .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()))
        {
            return None;
        }
        number
            .parse::<f64>()
            .ok()
            .filter(|n| (1.0..=288.0).contains(n))
    }

    pub fn validate(&self, role: &str) -> Result<()> {
        if !matches!(
            role,
            "title" | "subtitle" | "credit" | "note" | "lyric" | "expression" | "keyMeter"
        ) || *self == Self::default()
        {
            return Err(format!("字体设置为空或用途无效：{role}"));
        }
        if self.size.is_some() && self.points().is_none() {
            return Err("字号应为 1 至 288 pt，如 12.5pt".into());
        }
        if let Some(f) = &self.family {
            if f.chars().count() > 160
                || f.split(',').any(|item| item.trim().is_empty())
                || !f
                    .chars()
                    .all(|c| c.is_alphanumeric() || " -_.,()·".contains(c))
            {
                return Err("字体名称无效".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paper {
    A3,
    #[default]
    A4,
    A5,
    B5,
    Letter,
    Custom([String; 2]),
}

pub struct PageSize {
    pub name: &'static str,
    pub width: f64,
    pub height: f64,
    pub margins: [f64; 4],
}

/// 整栏左右共预留 10 pt，剩余空间用于排谱。
pub fn notation_width_pt(available: f64) -> Result<f64> {
    const RESERVED_PT: f64 = 10.;
    if !available.is_finite() || available <= RESERVED_PT {
        return Err("谱面宽度须大于 10 pt（约 3.528 mm），以留出左右空白".into());
    }
    Ok(available - RESERVED_PT)
}

impl Print {
    pub fn line_gap_mm(&self) -> Result<Option<f64>> {
        let gap = self.line_gap.as_deref().map(millimeters).transpose()?;
        if gap.is_some_and(|mm| mm < 0.1) {
            return Err("谱线间距不能小于 0.1 毫米".into());
        }
        Ok(gap)
    }

    pub fn width_pt(&self) -> Result<Option<f64>> {
        let Some(text) = &self.width else {
            return Ok(None);
        };
        let width = millimeters(text)? * 72. / 25.4;
        notation_width_pt(width)?;
        Ok(Some(width))
    }

    pub fn page_mm(&self) -> Result<Option<PageSize>> {
        let Some(paper) = &self.paper else {
            if self.landscape || self.margins.is_some() {
                return Err("请先用 paper 指定纸张".into());
            }
            return Ok(None);
        };
        let (name, mut width, mut height) = match paper {
            Paper::A3 => ("A3", 297., 420.),
            Paper::A4 => ("A4", 210., 297.),
            Paper::A5 => ("A5", 148., 210.),
            Paper::B5 => ("B5", 176., 250.),
            Paper::Letter => ("Letter", 215.9, 279.4),
            Paper::Custom([w, h]) => ("custom", page_length(w)?, page_length(h)?),
        };
        if width > height {
            return Err("自定义纸张按短边、长边填写，横向请用 orientation=landscape".into());
        }
        if self.landscape {
            std::mem::swap(&mut width, &mut height);
        }
        let mut margins = [15.; 4];
        if let Some(values) = &self.margins {
            for (n, value) in margins.iter_mut().zip(values) {
                *n = page_length(value)?;
            }
        }
        let [top, right, bottom, left] = margins;
        let pt = |mm: f64| mm * 72. / 25.4;
        if notation_width_pt(pt(width) - pt(left) - pt(right)).is_err() || height <= top + bottom {
            return Err("页边距过大或纸张太小，无法容纳谱面".into());
        }
        Ok(Some(PageSize {
            name,
            width,
            height,
            margins,
        }))
    }
}

fn page_length(value: &str) -> Result<f64> {
    value
        .strip_suffix("mm")
        .filter(|s| {
            s.split('.')
                .all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
        })
        .and_then(|s| s.parse().ok())
        .filter(|v| (0.0..=2000.0).contains(v))
        .ok_or_else(|| format!("无效的纸张尺寸或页边距 {value}"))
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum View {
    #[default]
    Staff,
    Jianpu,
    Mixed,
    Single,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Clef {
    #[default]
    Treble,
    Bass,
    Alto,
    Tenor,
    Percussion,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Music {
    pub key: String,
    pub meter: Meter,
    pub parts: Vec<Part>,
    pub staff_groups: Vec<StaffGroup>,
    pub measures: Vec<Measure>,
    pub boundaries: Vec<Boundary>,
    pub groups: Vec<BarGroup>,
    pub marks: Vec<Mark>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instrument: Option<String>,
    pub id: PartId,
    pub name: String,
    pub staves: Vec<Staff>,
    pub voices: Vec<Voice>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Voice {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instrument: Option<String>,
    pub id: VoiceId,
    pub name: String,
    pub staff: StaffId,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Staff {
    pub id: StaffId,
    pub name: String,
    pub clef: Clef,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaffGroup {
    pub id: GroupId,
    pub brace: bool,
    pub staves: Vec<StaffId>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Measure {
    pub id: MeasureId,
    pub number: Option<String>,
    pub pickup: bool,
    pub key: Option<String>,
    pub cancel: bool,
    pub meter: Option<Meter>,
    pub voices: BTreeMap<VoiceId, Vec<Node>>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Boundary {
    pub id: BoundaryId,
    pub line: Barline,
    pub flow: Flow,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flow {
    #[default]
    Auto,
    Line,
    Page,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Barline {
    #[default]
    Omitted,
    Single,
    Double,
    Final,
    Dashed,
    Hidden,
    Repeat {
        start: bool,
        end: Option<u16>,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarGroup {
    pub id: GroupId,
    pub voice: VoiceId,
    pub start: MeasureId,
    pub end: MeasureId,
    pub kind: BarGroupKind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarGroupKind {
    MultiRest,
    RepeatBars,
}

impl NotaScore {
    pub fn header_visible(&self) -> bool {
        !self.print.hide.iter().any(|field| field == "header")
    }

    pub fn credits(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for (name, role) in [
            (&self.lyricist, "作词"),
            (&self.composer, "作曲"),
            (&self.arranger, "编曲"),
        ] {
            if let Some(text) = name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                lines.push(format!("{role}：{text}"));
            }
        }
        if let Some(text) = &self.credit {
            lines.extend(
                text.lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
            );
        }
        lines
    }
}

impl Default for NotaScore {
    fn default() -> Self {
        let mut ids = Ids::default();
        let staff = Staff {
            id: ids.alloc(),
            name: String::new(),
            clef: Clef::Treble,
        };
        let voice = Voice {
            instrument: None,
            id: ids.alloc(),
            name: String::new(),
            staff: staff.id,
        };
        let part = Part {
            instrument: None,
            id: ids.alloc(),
            name: String::new(),
            staves: vec![staff],
            voices: vec![voice],
        };
        Self {
            view: View::Staff,
            print: Print::default(),
            title: None,
            subtitle: None,
            lyricist: None,
            composer: None,
            arranger: None,
            credit: None,

            body: Body::Music(Music {
                key: "C".into(),
                meter: Meter::None,
                parts: vec![part],
                staff_groups: vec![],
                measures: vec![],
                boundaries: vec![],
                groups: vec![],
                marks: vec![],
            }),
        }
    }
}
impl NotaScore {
    pub fn music(&self) -> Result<&Music> {
        match &self.body {
            Body::Music(m) => Ok(m),
            _ => Err("独立符号谱没有小节".into()),
        }
    }
    pub fn music_mut(&mut self) -> Result<&mut Music> {
        match &mut self.body {
            Body::Music(m) => Ok(m),
            _ => Err("独立符号谱没有小节".into()),
        }
    }
}
impl Music {
    pub fn voices(&self) -> impl Iterator<Item = &Voice> {
        self.parts.iter().flat_map(|p| &p.voices)
    }
    pub fn staves(&self) -> impl Iterator<Item = &Staff> {
        self.parts.iter().flat_map(|p| &p.staves)
    }
}
impl Measure {
    pub fn new(id: MeasureId) -> Self {
        Self {
            id,
            number: None,
            pickup: false,
            key: None,
            cancel: false,
            meter: None,
            voices: BTreeMap::new(),
        }
    }
}
impl Boundary {
    pub fn new(id: BoundaryId) -> Self {
        Self {
            id,
            line: Barline::Omitted,
            flow: Flow::Auto,
        }
    }
}

pub fn valid_instrument(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}
