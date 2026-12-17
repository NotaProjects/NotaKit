use crate::{header::positive, lex::*, rules};
use nota_score::*;

#[derive(Default)]
pub(super) struct LyricOptions {
    pub verse: Option<u16>,
    pub position: Option<String>,
    pub until: Option<String>,
}
pub(super) struct Command {
    pub scope: Option<Scope>,
    pub order: Option<usize>,
    pub lyric: LyricOptions,
    pub staff_index: Option<u16>,
    pub default_destinations: Vec<bool>,
    pub at: usize,
    pub name: String,
    pub args: Vec<String>,
    pub block: Option<Vec<Item>>,
}
pub(super) struct Item {
    pub at: usize,
    pub kind: Kind,
}
pub(super) enum Kind {
    Atom(Event, Vec<(Note, Option<usize>)>),
    Cmd(Command),
    Line(Barline, bool),
    Open(Vec<u16>),
    Close,
    Tie(Option<usize>),
}
impl Item {
    pub fn name(&self) -> &str {
        if let Kind::Cmd(c) = &self.kind {
            &c.name
        } else {
            ""
        }
    }
    pub fn command(self) -> Parsed<Command> {
        if let Kind::Cmd(c) = self.kind {
            Ok(c)
        } else {
            Err((self.at, "应写指令".into()))
        }
    }
}

fn tie(r: &mut Reader) -> Parsed<Option<usize>> {
    if !r.eat("(") {
        return Ok(None);
    }
    let t = r.next()?;
    let i = positive(t.text).ok_or((t.at, "延音目标应为正整数".into()))?;
    r.expect(")")?;
    Ok(Some(i as usize))
}

fn note(s: &str, at: usize, ids: &mut Ids) -> Parsed<Note> {
    let invalid = || {
        (
            at,
            "请写固定音名和八度，如 C4，音符间用空格或换行分隔".into(),
        )
    };
    let step = s
        .chars()
        .next()
        .filter(|c| matches!(c, 'A'..='G'))
        .ok_or_else(invalid)?;
    let s = &s[1..];
    let symbol = ["bb", "##", "n", "b", "#", ""]
        .into_iter()
        .find(|x| s.starts_with(x))
        .unwrap();
    let alter = match symbol {
        "bb" => -2,
        "b" => -1,
        "#" => 1,
        "##" => 2,
        _ => 0,
    };
    let [octave @ b'0'..=b'9'] = s[symbol.len()..].as_bytes() else {
        return Err(invalid());
    };
    let octave = (octave - b'0') as i8;
    let accidental = if symbol == "n" {
        Accidental::Force
    } else {
        Accidental::Auto
    };
    Ok(Note {
        id: ids.alloc(),
        pitch: Pitch {
            step,
            alter,
            octave,
        },
        accidental,
        head: Notehead::Normal,
    })
}

fn atom(t: Token, r: &mut Reader, ids: &mut Ids) -> Parsed<Kind> {
    let mut ties = vec![];
    let (base, unit) = if t.text == "<" {
        let mut notes = vec![];
        while !r.eat(">") {
            let p = r.next()?;
            let n = note(p.text, p.at, ids)?;
            if r.eat("~") {
                ties.push((n.clone(), tie(r)?));
            }
            notes.push(n);
        }
        if notes.is_empty() {
            return Err((t.at, "和弦至少有一个音".into()));
        }
        let unit = if r.peek().text.starts_with('/') {
            Some(&r.next()?.text[1..])
        } else {
            None
        };
        (EventKind::Chord(notes), unit)
    } else {
        let (name, unit) = t
            .text
            .split_once('/')
            .map_or((t.text, None), |(v, u)| (v, Some(u)));
        let base = match name {
            "X" => EventKind::Rhythm,
            "_" => {
                if unit.is_some() {
                    EventKind::Blank
                } else {
                    EventKind::BlankBar
                }
            }
            "R" => EventKind::Rest,
            "!skip" => EventKind::Skip,
            s if s.starts_with('R') => {
                let hint = match s {
                    "R4" => "四分休止符请写 R 或 R/4",
                    "R2" => "二分休止符请写 R/2",
                    _ => "时值请写 R/8 这样的形式",
                };
                return Err((t.at, format!("休止符没有八度。{hint}")));
            }
            _ => EventKind::Chord(vec![note(name, t.at, ids)?]),
        };
        (base, unit)
    };
    let d = match unit {
        None if base == EventKind::BlankBar => None,
        None => Some(Duration::default()),
        Some(v) => Some(rules::duration(v).ok_or((t.at, "音符时值无效".into()))?),
    };
    Ok(Kind::Atom(Event::new(ids.alloc(), base, d), ties))
}

fn unquote(value: &str) -> String {
    value[1..value.len() - 1]
        .replace("\\\"", "\"")
        .replace("\\\\", "\\")
}

fn command(t: Token, r: &mut Reader, ids: &mut Ids, depth: u8) -> Parsed<Kind> {
    let name = &t.text[1..];
    let mut args = r.arguments()?;
    let order = if (name == "at" || name == "start" || rules::range(name))
        && args.last().is_some_and(|arg| arg.starts_with("order="))
    {
        let arg = args.pop().unwrap();
        Some(
            arg[6..]
                .parse::<usize>()
                .ok()
                .filter(|v| *v > 0)
                .ok_or((t.at, "记号顺序应为正整数".into()))?,
        )
    } else {
        None
    };
    let mut lyric = LyricOptions::default();
    if name == "lyric" {
        let count = args.iter().take_while(|s| s.starts_with('"')).count();
        for arg in args.drain(count..) {
            let fail = || (t.at, format!("歌词参数无效或重复 {arg}"));
            match arg.split_once('=') {
                Some(("verse", v)) if lyric.verse.is_none() && count == 1 => {
                    lyric.verse = Some(positive(v).ok_or_else(fail)?)
                }
                Some(("position", v)) if lyric.position.is_none() && count == 1 => {
                    lyric.position = Some(match v {
                        "single" | "begin" | "middle" | "end" => v.into(),
                        _ if v.starts_with('"') && v.ends_with('"') => unquote(v),
                        _ => return Err(fail()),
                    });
                }
                Some(("until", v)) if lyric.until.is_none() && rules::identifier(v) => {
                    lyric.until = Some(v.into())
                }
                _ => return Err(fail()),
            }
        }
    }
    let staff_index = if name == "onStaff" {
        args.first()
            .and_then(|s| s.strip_prefix("index="))
            .and_then(positive)
    } else {
        None
    };
    let mut default_destinations = Vec::new();
    for (i, v) in args.iter_mut().enumerate() {
        if rules::navigation(name) {
            let default = name == "dsAlCoda" && v == "*";
            default_destinations.push(default);
            if default {
                continue;
            }
        }
        let flexible = rules::navigation(name) || i == 0 && matches!(name, "finger" | "symbol");
        if flexible && !v.starts_with('"') {
            let valid = match name {
                "finger" => matches!(v.as_str(), "0" | "1" | "2" | "3" | "4" | "5"),
                "symbol" => rules::symbol(v),
                _ => rules::identifier(v),
            };
            if !valid {
                return Err((t.at, format!("!{name} 的文字请加双引号")));
            }
        }
        let label = i == 0 && matches!(name, "staff" | "voice" | "onStaff");
        if label
            && !v.starts_with('"')
            && !rules::identifier(v)
            && !(name == "onStaff" && v.strip_prefix("index=").and_then(positive).is_some())
        {
            return Err((t.at, "特殊名称请加双引号".into()));
        }
        if rules::quoted(name, i)
            || ((label || flexible) && v.starts_with('"'))
            || rules::range(name)
            || (name == "start" && i >= 2)
        {
            if !v.starts_with('"') {
                return Err((t.at, format!("!{name} 的文字请加双引号")));
            }
            *v = unquote(v);
        } else if v.contains('"') {
            return Err((t.at, format!("!{name} 的参数无需引号")));
        }
    }
    let open = r.eat("{");
    if (open && lyric.until.is_some()) || !rules::valid(name, &args, open) {
        let example = match name {
            "tuplet" => "!tuplet(5,4){C4/16 D4/16 E4/16 F4/16 G4/16}",
            "triplet" => "!triplet{C4/8 D4/8 E4/8}",
            "at" => "!at(1/4){!mf}",
            "part" => r#"!part("钢琴"){C4}"#,
            "voice" => "!voice(top){C4}",
            "staff" => "!staff(upper,treble){C4}",
            "lyric" => r#"!lyric("春") C4"#,
            "barNumber" => r#"!barNumber("12a")"#,
            "hidden" => "!hidden R/8",
            "tempo" => "!tempo(96)",
            _ => return Err((t.at, format!("未知指令或用法错误 !{name}"))),
        };
        return Err((t.at, format!("!{name} 用法错误，可写作 {example}")));
    }
    let block = if open {
        let list = items(r, ids, depth + 1)?;
        r.expect("}")?;
        if list.is_empty() && !matches!(name, "voice" | "staff" | "part") {
            return Err((t.at, format!("!{name} 不能为空")));
        }
        Some(list)
    } else {
        None
    };
    Ok(Kind::Cmd(Command {
        scope: None,
        order,
        lyric,
        staff_index,
        default_destinations,
        at: t.at,
        name: name.into(),
        args,
        block,
    }))
}
pub(super) fn items(r: &mut Reader, ids: &mut Ids, depth: u8) -> Parsed<Vec<Item>> {
    if depth > 64 {
        return Err((r.peek().at, "嵌套过深".into()));
    }
    let mut list = vec![];
    while !r.peek().text.is_empty() && r.peek().text != "}" {
        let t = r.next()?;
        let kind = match t.text {
            "~" => Kind::Tie(tie(r)?),
            "[" => {
                let mut passes = vec![];
                loop {
                    let v = r.next()?;
                    let pass = positive(v.text).ok_or((v.at, "正文中 [ 后须写房号".into()))?;
                    if passes.contains(&pass) {
                        return Err((v.at, "房号重复".into()));
                    }
                    passes.push(pass);
                    if !r.eat(",") {
                        break;
                    }
                }
                Kind::Open(passes)
            }
            "]" => Kind::Close,
            "|" => Kind::Line(Barline::Single, false),
            "||" => Kind::Line(Barline::Double, false),
            "|]" => Kind::Line(Barline::Final, false),
            "!hiddenBar" => Kind::Line(Barline::Hidden, false),
            "!dashedBar" => Kind::Line(Barline::Dashed, false),
            "|:" => Kind::Line(
                Barline::Repeat {
                    start: true,
                    end: None,
                },
                false,
            ),
            s if s.starts_with(":|") => {
                let start = s.ends_with(':');
                let suffix = s[2..].trim_end_matches(':');
                let count = if suffix.is_empty() {
                    2
                } else {
                    suffix
                        .strip_prefix('x')
                        .and_then(positive)
                        .ok_or((t.at, "反复次数应为正整数".into()))?
                };
                Kind::Line(
                    Barline::Repeat {
                        start,
                        end: Some(count),
                    },
                    suffix.is_empty(),
                )
            }
            s if s.starts_with('!') && !s.starts_with("!skip/") => command(t, r, ids, depth)?,
            _ => atom(t, r, ids)?,
        };
        list.push(Item { at: t.at, kind });
    }
    Ok(list)
}
