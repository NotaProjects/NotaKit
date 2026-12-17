use super::*;

// Find the outermost timing or grace group that must be enclosed along with
// a range endpoint. Named endpoints can cross a group without splitting it.
#[derive(Clone, Copy)]
struct Enclosure {
    id: u32,
    first: EventId,
    last: EventId,
}

#[derive(Default)]
struct Paths {
    at: BTreeMap<EventId, Vec<Enclosure>>,
}
impl Paths {
    fn events(&mut self, events: &[Event]) -> Vec<EventId> {
        let mut ids = vec![];
        for e in events {
            self.at.insert(e.id, vec![]);
            ids.push(e.id);
            for grace in [&e.before, &e.after] {
                if let (Some(a), Some(b)) = (grace.first(), grace.last()) {
                    let inner = Enclosure {
                        id: a.id.0,
                        first: a.id,
                        last: b.id,
                    };
                    for g in grace {
                        self.at.insert(g.id, vec![inner]);
                    }
                }
            }
        }
        ids
    }
    fn nodes(&mut self, nodes: &[Node], index: &Index) -> Vec<EventId> {
        let mut seq = vec![];
        for node in nodes {
            let (id, contents) = match node {
                Node::Event(e) => {
                    seq.extend(self.events(std::slice::from_ref(e)));
                    continue;
                }
                Node::Tremolo(t) => (t.id, self.events(&t.events)),
                Node::Tuplet(t) => (t.id, self.nodes(&t.children, index)),
            };
            let edge = Enclosure {
                id: id.0,
                first: contents[0],
                last: *contents.last().unwrap(),
            };
            for e in &contents {
                self.at.get_mut(e).unwrap().insert(0, edge);
                let parent = index.events[e].event;
                for g in parent.before.iter().chain(&parent.after) {
                    self.at.get_mut(&g.id).unwrap().insert(0, edge);
                }
            }
            seq.extend(contents);
        }
        seq
    }
    fn wrapper(&self, a: EventId, b: EventId, left: bool) -> Option<Option<u32>> {
        let here = &self.at[&a];
        let other = &self.at[&b];
        let skip = here
            .iter()
            .zip(other)
            .take_while(|(x, y)| x.id == y.id)
            .count();
        let extra = &here[skip..];
        extra
            .iter()
            .all(|e| if left { e.first == a } else { e.last == a })
            .then(|| extra.first().map(|e| e.id))
    }
}

struct Span {
    start: EventId,
    end: EventId,
    name: String,
    open: String,
}
impl Writer<'_> {
    pub(super) fn ranges(&mut self) -> Result<()> {
        let mut paths = Paths::default();
        let mut spans = vec![];
        let mut words = BTreeMap::new();
        for bar in &self.m.measures {
            for nodes in bar.voices.values() {
                paths.nodes(nodes, &self.idx);
            }
        }
        for mark in &self.m.marks {
            match &mark.kind {
                MarkKind::Range {
                    name,
                    args,
                    start,
                    end,
                } => {
                    let mut open = format!("!{name}");
                    let mut params = args.iter().map(|s| quote(s)).collect::<Vec<_>>();
                    if let Some(order) = self.order.get(&mark.id) {
                        params.push(format!("order={order}"));
                    }
                    if !params.is_empty() {
                        open.push_str(&format!("({})", params.join(",")));
                    }
                    spans.push(Span {
                        start: *start,
                        end: *end,
                        name: name.clone(),
                        open,
                    });
                }
                MarkKind::Lyric {
                    start,
                    end,
                    verse,
                    text,
                    position,
                } => {
                    let lines: &mut BTreeMap<u16, _> = words.entry((*start, *end)).or_default();
                    lines.insert(*verse, (text, position));
                }
                _ => (),
            }
        }
        for ((start, end), lines) in words {
            let mut emit = |open: String| {
                if let Some(end) = end {
                    spans.push(Span {
                        start,
                        end,
                        name: "lyric".into(),
                        open,
                    });
                } else {
                    self.marks.entry(start).or_default().before.push(open);
                }
            };
            // 连续多段共用一条指令。单独的高段号直接写 verse，避免生成大量空字符串。
            let last = *lines.keys().next_back().unwrap() as usize;
            if (last <= 2 || last == lines.len()) && lines.values().all(|(_, pos)| pos.is_none()) {
                let mut texts = vec![String::new(); last];
                for (verse, (text, _)) in lines {
                    texts[verse as usize - 1] = text.clone();
                }
                emit(call("lyric", &texts)?);
            } else {
                for (verse, (text, position)) in lines {
                    let mut options = quote(text);
                    if verse > 1 {
                        options.push_str(&format!(",verse={verse}"));
                    }
                    if let Some(position) = position {
                        options.push_str(",position=");
                        if matches!(position.as_str(), "single" | "begin" | "middle" | "end") {
                            options.push_str(position);
                        } else {
                            options.push_str(&quote(position));
                        }
                    }
                    emit(format!("!lyric({options})"));
                }
            }
        }
        // 优先用花括号表示歌词延长线，只有交叉或跨越计时组边界时才标出终点。
        let loc = |e| &self.idx.events[&e];
        // 同首尾的嵌套范围按名称稳定输出，避免按闭合顺序读入后每次互换内外层。
        let order = |s: &Span| {
            (
                s.name != "lyric",
                loc(s.start).order,
                std::cmp::Reverse(loc(s.end).order),
            )
        };
        spans.sort_by(|a, b| order(a).cmp(&order(b)).then_with(|| a.open.cmp(&b.open)));
        let mut accepted = Vec::<(VoiceId, usize, usize)>::new();
        for (i, span) in spans.into_iter().enumerate() {
            let (a, b) = (span.start, span.end);
            let (x, y) = (loc(a).order, loc(b).order);
            let v = loc(a).voice;
            let crossing = accepted.iter().any(|&(voice, l, r)| {
                v == voice && ((l < x && x <= r && r < y) || (x < l && l <= y && y < r))
            });
            let left = paths.wrapper(a, b, true);
            let right = paths.wrapper(b, a, false);
            let changes_endpoint = matches!(
                span.name.as_str(),
                "slur" | "glissando" | "circle" | "bracket"
            ) && (matches!(left, Some(Some(_)))
                && !loc(a).event.before.is_empty()
                || matches!(right, Some(Some(_))) && !loc(b).event.after.is_empty());
            if crossing || changes_endpoint || left.is_none() || right.is_none() {
                let label = format!("r{}", i + 1);
                let start = if span.name == "lyric" {
                    format!("{},until={label})", span.open.strip_suffix(')').unwrap())
                } else {
                    let args = span
                        .open
                        .split_once('(')
                        .map_or(String::new(), |(_, args)| {
                            format!(",{}", &args[..args.len() - 1])
                        });
                    format!("!start({},{label}{args})", span.name)
                };
                self.marks.entry(a).or_default().before.push(start);
                self.marks
                    .entry(b)
                    .or_default()
                    .after
                    .push(format!("!end({label})"));
            } else {
                accepted.push((v, x, y));
                let open = match left.unwrap() {
                    Some(id) => self.groups.entry(id).or_default(),
                    None => self.marks.entry(a).or_default(),
                };
                open.open.push((y, span.open));
                let close = match right.unwrap() {
                    Some(id) => self.groups.entry(id).or_default(),
                    None => self.marks.entry(b).or_default(),
                };
                close.close += 1;
            }
        }
        for d in self.marks.values_mut().chain(self.groups.values_mut()) {
            d.open.sort_by_key(|s| std::cmp::Reverse(s.0));
        }
        Ok(())
    }
}
