use crate::{header, rules};
use nota_score::*;
use std::collections::{BTreeMap, BTreeSet};

mod bars;
mod events;
mod marks;
mod parts;
mod ranges;

pub fn write(score: &NotaScore) -> Result<String> {
    write_with_header(score, false)
}

/// The original header spelling belongs to the text adapter, not the score.
pub fn write_with_header(score: &NotaScore, explicit: bool) -> Result<String> {
    write_validated(ValidatedScore::new(score)?, explicit)
}

pub fn write_validated(checked: ValidatedScore<'_>, explicit: bool) -> Result<String> {
    let (score, index) = checked.into_parts();
    for length in [&score.print.width, &score.print.line_gap]
        .into_iter()
        .flatten()
    {
        if !header::valid_length(length) {
            return Err(format!("印刷尺寸 {length} 无法用 NotaScript 写出"));
        }
    }
    let body = match &score.body {
        Body::Music(m) => Writer::new(m, index).render()?,
        Body::Symbols(symbols) => symbols
            .iter()
            .map(|s| call("symbol", &s.args))
            .collect::<Result<Vec<_>>>()?
            .join(" "),
    };
    header::write(score, explicit, body)
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
fn label(s: &str) -> String {
    if rules::identifier(s) {
        s.to_owned()
    } else {
        quote(s)
    }
}

fn call(name: &str, args: &[String]) -> Result<String> {
    if !rules::valid(name, args, false) {
        return Err(format!("!{name} 的参数无法用 NotaScript 表达"));
    }
    let mut out = format!("!{name}");
    if !args.is_empty() {
        out.push('(');
        for (i, arg) in args.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            if rules::quoted(name, i) {
                out.push_str(&quote(arg));
            } else if rules::navigation(name) {
                out.push_str(&label(arg));
            } else if i == 0
                && (name == "finger" && !matches!(arg.as_str(), "0" | "1" | "2" | "3" | "4" | "5")
                    || name == "symbol" && !rules::symbol(arg))
            {
                out.push_str(&quote(arg));
            } else {
                out.push_str(arg);
            }
        }
        out.push(')');
    }
    Ok(out)
}

#[derive(Default)]
struct Decoration {
    before: Vec<String>,
    after: Vec<String>,
    open: Vec<(usize, String)>,
    close: usize,
}

type Bar = (VoiceId, usize);
#[derive(Default)]
struct BarText {
    ending: Option<String>,
    close: bool,
    fields: Vec<String>,
    at: Vec<String>,
    tail: Vec<String>,
}

struct Writer<'a> {
    m: &'a Music,
    idx: Index<'a>,
    ids: BTreeMap<MeasureId, usize>,
    staff: BTreeMap<StaffId, &'a str>,
    bars: BTreeMap<Bar, BarText>,
    lines: BTreeMap<Bar, String>,
    spans: BTreeMap<Bar, (BarGroupKind, usize)>,
    inside: BTreeSet<Bar>,
    marks: BTreeMap<EventId, Decoration>,
    order: BTreeMap<MarkId, usize>,
    ties: BTreeMap<NoteId, String>,
    groups: BTreeMap<u32, Decoration>,
}
impl<'a> Writer<'a> {
    fn new(m: &'a Music, idx: Index<'a>) -> Self {
        let ids = m
            .measures
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id, i))
            .collect();
        let staff = m.staves().map(|s| (s.id, s.name.as_str())).collect();
        Self {
            m,
            idx,
            ids,
            staff,
            bars: BTreeMap::new(),
            lines: BTreeMap::new(),
            spans: BTreeMap::new(),
            inside: BTreeSet::new(),
            marks: BTreeMap::new(),
            order: BTreeMap::new(),
            ties: BTreeMap::new(),
            groups: BTreeMap::new(),
        }
    }
    fn render(mut self) -> Result<String> {
        self.boundaries()?;
        self.preserve_order()?;
        self.attach_marks()?;
        self.ranges()?;
        self.group_marks()?;
        self.parts()
    }
}
