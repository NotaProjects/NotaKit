use crate::lex::{Parsed, Reader};
use nota_score::*;
use std::collections::BTreeSet;

pub(crate) fn parse_clef(s: &str) -> Option<Clef> {
    Some(match s {
        "treble" => Clef::Treble,
        "bass" => Clef::Bass,
        "alto" => Clef::Alto,
        "tenor" => Clef::Tenor,
        "percussion" => Clef::Percussion,
        _ => return None,
    })
}
pub(crate) fn clef_name(c: Clef) -> &'static str {
    match c {
        Clef::Treble => "treble",
        Clef::Bass => "bass",
        Clef::Alto => "alto",
        Clef::Tenor => "tenor",
        Clef::Percussion => "percussion",
    }
}

pub(crate) fn parse_meter(s: &str) -> Option<Meter> {
    if s == "none" {
        return Some(Meter::None);
    }
    if s == "free" {
        return Some(Meter::Free);
    }
    let (top, bottom) = s.split_once('/')?;
    // 多读一组交给拍号校验，避免超长分子列表分配无界空间。
    let groups = top.split('+')
        .take(Meter::MAX_BEATS as usize + 1)
        .map(positive)
        .collect::<Option<Vec<u16>>>()?;
    let meter = Meter::Fixed {
        groups,
        unit: positive(bottom)?,
    };
    meter.capacity().ok()?;
    Some(meter)
}
pub(crate) fn meter_name(meter: &Meter) -> String {
    match meter {
        Meter::Free => "free".into(),
        Meter::Fixed { groups, unit } => format!(
            "{}/{}",
            groups
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join("+"),
            unit
        ),
        Meter::None => "none".into(),
    }
}
pub(crate) fn positive(s: &str) -> Option<u16> {
    if s.starts_with('0') || !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}
pub(crate) fn valid_length(s: &str) -> bool {
    millimeters(s).is_ok()
}
pub(crate) fn valid_key(s: &str) -> bool {
    fifths(s).is_ok()
}

pub(crate) fn read(r: &mut Reader) -> Parsed<NotaScore> {
    let mut score = NotaScore::default();
    if !r.eat("[") {
        return Ok(score);
    }
    if !r.eat("nota") {
        return Err((
            r.peek().at,
            "谱首必须以 nota 开始，正文从房号开始时请加 [nota]".into(),
        ));
    }
    if r.eat("]") {
        return Ok(score);
    }
    let mut seen = BTreeSet::new();
    let Body::Music(m) = &mut score.body else {
        unreachable!()
    };
    loop {
        let k = r.next()?;
        if !seen.insert(k.text) {
            return Err((k.at, format!("重复谱首参数 {}", k.text)));
        }
        r.expect("=")?;
        if let Some(role) = k.text.strip_suffix("Font") {
            let mut font = PrintFont::default();
            for arg in r.arguments()? {
                match arg.as_str() {
                    "bold" | "regular" if font.bold.is_none() => font.bold = Some(arg == "bold"),
                    "italic" | "upright" if font.italic.is_none() => {
                        font.italic = Some(arg == "italic")
                    }
                    size if size.ends_with("pt") && font.size.is_none() => font.size = Some(arg),
                    family
                        if family.len() >= 2
                            && family.starts_with('"')
                            && family.ends_with('"')
                            && font.family.is_none() =>
                    {
                        font.family = Some(family[1..family.len() - 1].into())
                    }
                    _ => return Err((k.at, format!("字体属性无效或重复：{arg}"))),
                }
            }
            font.validate(role).map_err(|e| (k.at, e))?;
            score.print.fonts.insert(role.into(), font);
        } else if k.text == "paper" && r.peek().text == "(" {
            score.print.paper =
                Some(Paper::Custom(r.arguments()?.try_into().map_err(|_| {
                    (k.at, "纸张尺寸请写作 paper=(180mm,240mm)".into())
                })?));
        } else if k.text == "margins" {
            score.print.margins = Some(
                r.arguments()?
                    .try_into()
                    .map_err(|_| (k.at, "请按上、右、下、左填写四个毫米页边距".into()))?,
            );
        } else if k.text == "hide" {
            let mut hide = BTreeSet::new();
            for item in r.arguments()? {
                if !matches!(
                    item.as_str(),
                    "clef" | "time" | "key" | "barlines" | "header"
                ) || !hide.insert(item.clone())
                {
                    return Err((k.at, "隐藏设置有误或重复".into()));
                }
                score.print.hide.push(item);
            }
            if hide.is_empty() {
                return Err((k.at, "请用 hide=(clef,key) 指定隐藏项".into()));
            }
        } else {
            let t = r.next()?;
            let invalid = || (t.at, format!("无效的 {} 参数", k.text));
            let text = || -> Parsed<Option<String>> {
                let inner = t
                    .text
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .ok_or_else(invalid)?;
                Ok(Some(inner.replace("\\\"", "\"").replace("\\\\", "\\")))
            };
            match k.text {
                "title" => score.title = text()?,
                "subtitle" => score.subtitle = text()?,
                "lyricist" => score.lyricist = text()?,
                "composer" => score.composer = text()?,
                "arranger" => score.arranger = text()?,
                "credit" => score.credit = text()?,
                "key" if valid_key(t.text) => m.key = t.text.to_owned(),
                "time" => m.meter = parse_meter(t.text).ok_or_else(invalid)?,
                "clef" => m.parts[0].staves[0].clef = parse_clef(t.text).ok_or_else(invalid)?,
                "view" => {
                    score.view = match t.text {
                        "staff" => View::Staff,
                        "single" => View::Single,
                        "mixed" => View::Mixed,
                        "jianpu" => View::Jianpu,
                        _ => return Err(invalid()),
                    }
                }
                "paper" => {
                    score.print.paper = Some(match t.text {
                        "A3" => Paper::A3,
                        "A4" => Paper::A4,
                        "A5" => Paper::A5,
                        "B5" => Paper::B5,
                        "Letter" => Paper::Letter,
                        _ => return Err(invalid()),
                    })
                }
                "orientation" => {
                    score.print.landscape = match t.text {
                        "landscape" => true,
                        "portrait" => false,
                        _ => return Err(invalid()),
                    }
                }
                "barNumbers" => {
                    score.print.bar_numbers = match t.text {
                        "system" => BarNumbers::System,
                        "off" => BarNumbers::Off,
                        n => BarNumbers::Every(n.parse().map_err(|_| invalid())?),
                    }
                }
                "lines" => {
                    score.print.lines = match t.text {
                        "auto" => LineMode::Auto,
                        "phrase" => LineMode::Phrase,
                        n => LineMode::Fixed(n.parse().map_err(|_| invalid())?),
                    }
                }
                "width" if valid_length(t.text) => score.print.width = Some(t.text.into()),
                "lineGap" if valid_length(t.text) => score.print.line_gap = Some(t.text.into()),
                "width" | "lineGap" | "key" => return Err(invalid()),
                _ => return Err((k.at, format!("未知谱首参数 {}", k.text))),
            }
        }
        if !r.eat(",") {
            break;
        }
    }
    r.expect("]")?;
    score.print.page_mm().map_err(|e| (r.peek().at, e))?;
    Ok(score)
}

pub(crate) fn write(score: &NotaScore, explicit: bool, body: String) -> Result<String> {
    let mut fields = vec![];
    for (name, value) in [
        ("title", &score.title),
        ("subtitle", &score.subtitle),
        ("lyricist", &score.lyricist),
        ("composer", &score.composer),
        ("arranger", &score.arranger),
        ("credit", &score.credit),
    ] {
        if let Some(text) = value {
            let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
            fields.push(format!("{name}=\"{escaped}\""));
        }
    }
    match score.view {
        View::Staff => (),
        View::Single => fields.push("view=single".into()),
        View::Jianpu => fields.push("view=jianpu".into()),
        View::Mixed => fields.push("view=mixed".into()),
    }
    if let Body::Music(m) = &score.body {
        if m.key != "C" {
            fields.push(format!("key={}", m.key));
        }
        if m.meter != Meter::None {
            fields.push(format!("time={}", meter_name(&m.meter)));
        }
        if let Some(staff) = m.staves().next() {
            if staff.name.is_empty() && staff.clef != Clef::Treble {
                fields.push(format!("clef={}", clef_name(staff.clef)));
            }
        }
    }
    for (role, font) in &score.print.fonts {
        let mut args = vec![];
        if let Some(family) = &font.family {
            args.push(format!("\"{family}\""));
        }
        if let Some(size) = &font.size {
            args.push(size.clone());
        }
        if let Some(bold) = font.bold {
            args.push(if bold { "bold" } else { "regular" }.into());
        }
        if let Some(italic) = font.italic {
            args.push(if italic { "italic" } else { "upright" }.into());
        }
        fields.push(format!("{role}Font=({})", args.join(",")));
    }
    if !score.print.hide.is_empty() {
        fields.push(format!("hide=({})", score.print.hide.join(",")));
    }
    if let Some(page) = score.print.page_mm()? {
        if let Some(Paper::Custom([w, h])) = &score.print.paper {
            fields.push(format!("paper=({w},{h})"));
        } else {
            fields.push(format!("paper={}", page.name));
        }
        if score.print.landscape {
            fields.push("orientation=landscape".into());
        }
        if let Some(margins) = &score.print.margins {
            fields.push(format!("margins=({})", margins.join(",")));
        }
    }
    if let Some(v) = &score.print.width {
        fields.push(format!("width={v}"));
    }
    match score.print.bar_numbers {
        BarNumbers::System => {}
        BarNumbers::Off => fields.push("barNumbers=off".into()),
        BarNumbers::Every(n) => fields.push(format!("barNumbers={n}")),
    }
    match score.print.lines {
        LineMode::Phrase => {}
        LineMode::Auto => fields.push("lines=auto".into()),
        LineMode::Fixed(n) => fields.push(format!("lines={n}")),
    }
    if let Some(v) = &score.print.line_gap {
        fields.push(format!("lineGap={v}"));
    }
    let mut header = if !fields.is_empty() {
        format!("[nota {}]", fields.join(","))
    } else if explicit || body.starts_with('[') {
        "[nota]".to_owned()
    } else {
        return Ok(body);
    };
    if !body.is_empty() {
        header.push(' ');
        header.push_str(&body);
    }
    Ok(header)
}
