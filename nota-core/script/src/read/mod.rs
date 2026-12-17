use crate::{header, lex::*, rules};
use items::*;
use nota_score::*;
use std::collections::BTreeMap;

mod bars;
mod events;
mod groups;
mod items;
mod marks;
mod parts;

pub fn parse(source: &str) -> std::result::Result<NotaScore, ParseError> {
    document(source).map_err(|f| ParseError::at(source, f))
}

fn document(source: &str) -> Parsed<NotaScore> {
    let mut r = Reader::new(source)?;
    let mut score = header::read(&mut r)?;
    let mut ids = score.ids();
    let list = items(&mut r, &mut ids, 0)?;
    if !r.peek().text.is_empty() {
        return Err((r.peek().at, "多余的右花括号".into()));
    }
    if list.first().is_some_and(|i| i.name() == "symbol") {
        let m = score.music().map_err(|e| (0, e))?;
        if m.key != "C" || m.meter != Meter::None || m.parts[0].staves[0].clef != Clef::Treble {
            return Err((0, "独立符号不设置谱号、调号或拍号".into()));
        }
        let mut symbols = vec![];
        for item in list {
            if item.name() != "symbol" {
                return Err((item.at, "独立符号不能与其他内容混写".into()));
            }
            symbols.push(Symbol {
                id: ids.alloc(),
                args: item.command()?.args,
            });
        }
        score.body = Body::Symbols(symbols);
    } else {
        let m = score.music_mut().map_err(|e| (0, e))?;
        let lanes = parts::collect(m, &mut ids, list)?;
        let mut context = Context {
            m,
            ids,
            nav: vec![],
            ordered: vec![],
            declared: BTreeMap::new(),
            repeats: BTreeMap::new(),
        };
        for (voice, lane) in lanes {
            Lane::new(&mut context, voice).read(lane)?;
        }
        // 只重排带顺序的记号，其他记号仍占原来的位置。
        let slots = &context.ordered;
        let mut ordered = slots
            .iter()
            .map(|&(index, order)| (order, context.m.marks[index].clone()))
            .collect::<Vec<_>>();
        ordered.sort_by_key(|(order, _)| *order);
        for (&(index, _), (_, mark)) in slots.iter().zip(ordered) {
            context.m.marks[index] = mark;
        }
        context.resolve_navigation()?;
        context.resolve_repeats()?;
    }
    score.validate().map_err(|e| (source.len(), e))?;
    Ok(score)
}

struct Context<'a> {
    m: &'a mut Music,
    ids: Ids,
    nav: Vec<(Command, Anchor)>,
    ordered: Vec<(usize, usize)>,
    declared: BTreeMap<(usize, &'static str), usize>,
    repeats: BTreeMap<usize, (usize, bool)>,
}

struct Lane<'a, 'b> {
    ctx: &'a mut Context<'b>,
    voice: Voice,
    pos: usize,
    nodes: Vec<Node>,
    vacant: Option<bool>,
    display: Option<StaffId>,
    grace: bool,
    before: Vec<Event>,
    pending: Vec<Command>,
    ties: Vec<(Note, Option<usize>)>,
    tie_at: usize,
    history: Vec<(EventId, bool)>,
    bar_groups: Vec<(usize, usize, BarGroupKind, usize)>,
    spans: BTreeMap<String, (Command, usize)>,
    ending: Option<(usize, Vec<u16>, usize)>,
    closed: bool,
    in_group: bool,
    needs_measure: Option<usize>,
}

impl<'a, 'b> Lane<'a, 'b> {
    fn new(ctx: &'a mut Context<'b>, voice: Voice) -> Self {
        Self {
            ctx,
            voice,
            pos: 0,
            nodes: vec![],
            vacant: None,
            display: None,
            grace: false,
            before: vec![],
            pending: vec![],
            ties: vec![],
            tie_at: 0,
            history: vec![],
            bar_groups: vec![],
            spans: BTreeMap::new(),
            ending: None,
            closed: false,
            in_group: false,
            needs_measure: None,
        }
    }
    fn read(mut self, list: Vec<Item>) -> Parsed<()> {
        self.sequence(list)?;
        self.flush()?;
        for (start, end, kind, at) in self.bar_groups {
            if end >= self.pos {
                return Err((at, "跨小节组超出声部长度".into()));
            }
            self.ctx.m.groups.push(BarGroup {
                id: self.ctx.ids.alloc(),
                voice: self.voice.id,
                kind,
                start: self.ctx.m.measures[start].id,
                end: self.ctx.m.measures[end].id,
            });
        }
        if let Some((_, _, at)) = self.ending {
            return Err((at, "房号未闭合".into()));
        }
        if let Some((cmd, _)) = self.spans.values().next() {
            return Err((cmd.at, "范围未闭合".into()));
        }
        if !self.ties.is_empty() {
            return Err((self.tie_at, "延音线缺少目标音".into()));
        }
        Ok(())
    }
    fn sequence(&mut self, list: Vec<Item>) -> Parsed<()> {
        for item in list {
            let at = item.at;
            if self.closed && !matches!(item.kind, Kind::Line(..)) {
                return Err((at, "房号结束后应写小节线".into()));
            }
            match item.kind {
                Kind::Line(line, implicit) => self.line(at, line, implicit)?,
                Kind::Open(passes) => self.open(at, passes)?,
                Kind::Close => self.close(at)?,
                Kind::Atom(event, ties) => self.push(at, event, ties)?,
                Kind::Tie(k) => self.tie(at, k)?,
                Kind::Cmd(mut cmd) => {
                    if let Some(items) = cmd.block.take() {
                        self.block(cmd, items)?;
                    } else {
                        self.single(cmd)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn single(&mut self, cmd: Command) -> Parsed<()> {
        let at = cmd.at;
        match cmd.name.as_str() {
            "barRest" | "repeatBar" | "repeatBeat" => {
                let kind = match cmd.name.as_str() {
                    "barRest" => EventKind::BarRest,
                    "repeatBar" => EventKind::RepeatBar,
                    _ => EventKind::RepeatBeat,
                };
                let event = Event::new(self.ctx.ids.alloc(), kind, None);
                self.push(at, event, vec![])
            }
            "multiRest" | "repeatBars" | "groupBars" => self.multiple(cmd),
            "lineBreak" | "pageBreak" | "toKey" | "toTime" | "pickup" | "barNumber" | "empty"
            | "absent" => self.property(cmd),
            "noVoice" => Err((at, "!noVoice 应独占一条谱表".into())),
            "group" => Err((at, "请在分部定义之前声明谱表组".into())),
            "symbol" => Err((at, "独立符号不能与普通谱面混写".into())),
            "lyric" if cmd.lyric.until.is_some() => self.endpoint(cmd),
            "start" | "end" => self.endpoint(cmd),
            "breath" | "caesura" | "pedalUp" => {
                let id = self.last(at)?.id;
                self.point(cmd, Anchor::After(id));
                Ok(())
            }
            name if rules::navigation(name) => {
                let start = matches!(name, "segno" | "coda");
                let before_body = self.nodes.is_empty() && self.vacant.is_none();
                if start != before_body || self.in_group || self.grace {
                    let where_ = if start {
                        "小节起点"
                    } else {
                        "小节末尾"
                    };
                    return Err((at, format!("!{name} 请写在{where_}")));
                }
                let id = self.measure(at)?.id;
                let anchor = if start {
                    Anchor::Start(id)
                } else {
                    Anchor::End(id)
                };
                self.ctx.nav.push((cmd, anchor));
                Ok(())
            }
            _ => {
                self.pending.push(cmd);
                Ok(())
            }
        }
    }
}
