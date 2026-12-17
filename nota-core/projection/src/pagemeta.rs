use crate::base::js;
pub const STANDARD_PAPERS: &[(&str, (f64, f64))] = &[
    ("A4", (595.0, 842.0)),
    ("A5", (420.0, 595.0)),
    ("B5", (499.0, 709.0)),
    ("Letter", (612.0, 792.0)),
    ("150×216mm", (425.197, 612.283)),
    ("155×240mm", (439.37, 680.315)),
];

pub fn standard_paper_of(w: f64, h: f64) -> Option<(&'static str, bool)> {
    let (a, b) = if w > h { (h, w) } else { (w, h) };
    STANDARD_PAPERS
        .iter()
        .find(|(_, (pw, ph))| (pw - a).abs() <= 2.0 && (ph - b).abs() <= 2.0)
        .map(|(name, _)| (*name, w > h))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeaderRole {
    Title,
    Subtitle,
    Scripture,
    Credit,
}

impl HeaderRole {
    pub fn as_str(self) -> &'static str {
        match self {
            HeaderRole::Title => "title",
            HeaderRole::Subtitle => "subtitle",
            HeaderRole::Scripture => "scripture",
            HeaderRole::Credit => "credit",
        }
    }
}

pub const HEADER_ROLES: [HeaderRole; 4] = [
    HeaderRole::Title,
    HeaderRole::Subtitle,
    HeaderRole::Scripture,
    HeaderRole::Credit,
];

pub fn header_role_of_credit(
    kind: Option<&str>,
    justify: Option<&str>,
    biggest: bool,
) -> Option<HeaderRole> {
    match kind.map(js::trim) {
        Some("title") => return Some(HeaderRole::Title),
        Some("subtitle") => return Some(HeaderRole::Subtitle),
        Some("scripture") => return Some(HeaderRole::Scripture),
        Some("credit" | "composer" | "lyricist" | "arranger" | "poet" | "words" | "translator") => {
            return Some(HeaderRole::Credit)
        }
        None | Some("") => {}
        Some(_) => return None,
    }
    if biggest && justify != Some("right") {
        return Some(HeaderRole::Title);
    }
    if justify == Some("right") {
        return Some(HeaderRole::Credit);
    }
    None
}
