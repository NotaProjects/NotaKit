use super::*;

fn navigation(
    m: &Music,
    name: &str,
    label: &Option<String>,
    target: Option<MarkId>,
    coda: Option<MarkId>,
) -> Result<String> {
    let destinations = [target, coda]
        .into_iter()
        .flatten()
        .map(|id| {
            m.marks.iter().find_map(|mark| match &mark.kind {
                MarkKind::Navigation { label, .. } if mark.id == id => label.as_deref(),
                _ => None,
            })
        })
        .collect::<Vec<_>>();
    if destinations.len() == 2
        && destinations.iter().any(Option::is_some)
        && destinations.iter().any(Option::is_none)
    {
        let args = destinations
            .iter()
            .map(|s| s.map_or_else(|| "*".into(), super::label))
            .collect::<Vec<_>>()
            .join(",");
        return Ok(format!("!{name}({args})"));
    }
    let args = label
        .iter()
        .cloned()
        .chain(destinations.into_iter().flatten().map(str::to_owned))
        .collect::<Vec<_>>();
    call(name, &args)
}

impl Writer<'_> {
    // 谱码按谱表、声部、小节读取。固定拍位先于事件，范围在终点闭合时入表。
    // 顺序影响同拍覆盖和图层，只有自然读入顺序不足以还原时才写出序号。
    pub(super) fn preserve_order(&mut self) -> Result<()> {
        let voices: BTreeMap<_, _> = self
            .m
            .parts
            .iter()
            .flat_map(|part| {
                part.staves.iter().flat_map(move |staff| {
                    part.voices
                        .iter()
                        .filter(move |voice| voice.staff == staff.id)
                })
            })
            .enumerate()
            .map(|(i, v)| (v.id, i))
            .collect();
        let mut previous = None;
        let mut previous_range = None;
        let mut needed = false;
        for mark in &self.m.marks {
            let (voice, bar, event, phase) = match mark.kind {
                MarkKind::Point { anchor, scope, .. } => match anchor {
                    Anchor::Before(id) | Anchor::After(id) => {
                        let loc = &self.idx.events[&id];
                        (
                            loc.voice,
                            loc.measure,
                            loc.order + 1,
                            usize::from(matches!(anchor, Anchor::After(_))),
                        )
                    }
                    Anchor::Start(id) | Anchor::End(id) | Anchor::Fixed(id, _) => {
                        let bar = self.ids[&id];
                        let tail = matches!((anchor, scope), (Anchor::End(_), Scope::Voice(_)));
                        (
                            self.host(bar, scope, tail)?,
                            bar,
                            if tail { usize::MAX } else { 0 },
                            0,
                        )
                    }
                },
                MarkKind::Range { start, end, .. } => {
                    // 跨出计时组的范围可能用 !end 提前闭合，不能按括号嵌套推断顺序。
                    if previous_range.is_some_and(|(a, b)| {
                        b == end
                            && (a != start
                                || !self.idx.events[&start].event.before.is_empty()
                                || !self.idx.events[&end].event.after.is_empty()
                                || self.idx.events[&start].measure != self.idx.events[&end].measure)
                    }) {
                        needed = true;
                        break;
                    }
                    previous_range = Some((start, end));
                    let loc = &self.idx.events[&end];
                    (loc.voice, loc.measure, loc.order + 1, 2)
                }
                _ => continue,
            };
            let inner_first = match &mark.kind {
                MarkKind::Range {
                    start, name, args, ..
                } => Some(std::cmp::Reverse((
                    self.idx.events[start].order,
                    name,
                    args,
                ))),
                _ => None,
            };
            let key = (voices[&voice], bar, event, phase, inner_first);
            if previous.is_some_and(|prev| prev > key) {
                needed = true;
                break;
            }
            previous = Some(key);
        }
        if needed {
            for mark in &self.m.marks {
                if matches!(mark.kind, MarkKind::Point { .. } | MarkKind::Range { .. }) {
                    self.order.insert(mark.id, self.order.len() + 1);
                }
            }
        }
        Ok(())
    }

    pub(super) fn attach_marks(&mut self) -> Result<()> {
        let mut ties = BTreeMap::new();
        for mark in &self.m.marks {
            match &mark.kind {
                MarkKind::Point {
                    name,
                    args,
                    scope,
                    anchor,
                } => {
                    let mut text = call(name, args)?;
                    let order = self
                        .order
                        .get(&mark.id)
                        .map(|n| format!(",order={n}"))
                        .unwrap_or_default();
                    match *anchor {
                        Anchor::Before(id) | Anchor::After(id) => {
                            let loc = self.idx.event(id)?;
                            let voice = self.m.voices().find(|v| v.id == loc.voice).unwrap();
                            let postfix = matches!(name.as_str(), "pedalUp" | "breath" | "caesura");
                            if !order.is_empty()
                                || rules::scope(name, voice) != *scope
                                || postfix != matches!(anchor, Anchor::After(_))
                            {
                                let pos = if matches!(anchor, Anchor::After(_)) {
                                    "after"
                                } else {
                                    "before"
                                };
                                text = format!(
                                    "!at({pos},{}{order}){{{text}}}",
                                    self.scope_label(*scope)
                                );
                            }
                            let d = self.marks.entry(id).or_default();
                            if matches!(anchor, Anchor::After(_)) {
                                d.after.push(text);
                            } else {
                                d.before.push(text);
                            }
                        }
                        Anchor::Fixed(m, t) => self.fixed(m, t, *scope, name, text, &order)?,
                        Anchor::End(m)
                            if name == "space"
                                && order.is_empty()
                                && matches!(scope, Scope::Voice(_)) =>
                        {
                            let i = self.ids[&m];
                            let v = self.host(i, *scope, true)?;
                            self.bars.entry((v, i)).or_default().tail.push(text);
                        }
                        Anchor::Start(m) | Anchor::End(m) => {
                            let i = self.ids[&m];
                            let v = self.host(i, *scope, false)?;
                            let pos = if matches!(anchor, Anchor::Start(_)) {
                                "start"
                            } else {
                                "end"
                            };
                            let scope = self.scope_label(*scope);
                            self.bars
                                .entry((v, i))
                                .or_default()
                                .at
                                .push(format!("!at({pos},{scope}{order}){{{text}}}"));
                        }
                    }
                }
                MarkKind::Navigation {
                    name,
                    label,
                    anchor,
                    target,
                    coda,
                } => {
                    let text = navigation(self.m, name, label, *target, *coda)?;
                    match *anchor {
                        Anchor::Fixed(m, t) => self.fixed(m, t, Scope::Global, name, text, "")?,
                        Anchor::Start(m) | Anchor::End(m) => {
                            let end = matches!(anchor, Anchor::End(_));
                            let i = self.ids[&m];
                            let v = self.host(i, Scope::Global, end)?;
                            let bar = self.bars.entry((v, i)).or_default();
                            if end {
                                bar.tail.push(text);
                            } else {
                                bar.fields.push(text);
                            }
                        }
                        _ => return Err(format!("跳转记号 !{name} 位置无效")),
                    }
                }
                MarkKind::Finger { note, text } => {
                    let (e, i) = self.idx.notes[note];
                    let mut args = vec![text.clone()];
                    if i > 0 {
                        args.push(format!("note={}", i + 1));
                    }
                    self.marks
                        .entry(e)
                        .or_default()
                        .before
                        .push(call("finger", &args)?);
                }
                MarkKind::Tie { from, to } => {
                    ties.insert(*from, *to);
                }
                _ => {}
            }
        }
        self.tie_targets(&ties);
        Ok(())
    }
    fn scope_label(&self, scope: Scope) -> String {
        match scope {
            Scope::Global => "global".into(),
            Scope::Voice(_) => "voice".into(),
            Scope::Staff(id) => format!(
                "staff={}",
                self.m.staves().position(|s| s.id == id).unwrap() + 1
            ),
        }
    }
    fn fixed(
        &mut self,
        m: MeasureId,
        t: Fraction,
        scope: Scope,
        name: &str,
        text: String,
        order: &str,
    ) -> Result<()> {
        let i = self.ids[&m];
        let v = self.host(i, scope, false)?;
        let voice = self.m.voices().find(|x| x.id == v).unwrap();
        let qualifier = if !matches!(name, "fine" | "toCoda")
            && (!rules::fixed(name) || rules::scope(name, voice) != scope)
        {
            format!(",{}", self.scope_label(scope))
        } else {
            String::new()
        };
        let offset = if t == Fraction::ZERO {
            "0".into()
        } else {
            format!("{}/{}", t.numerator(), t.denominator())
        };
        self.bars
            .entry((v, i))
            .or_default()
            .at
            .push(format!("!at({offset}{qualifier}{order}){{{text}}}"));
        Ok(())
    }

    fn tie_targets(&mut self, ties: &BTreeMap<NoteId, NoteId>) {
        for (&from, &to) in ties {
            let (source, _) = self.idx.notes[&from];
            let (target, k) = self.idx.notes[&to];
            let sources = self.idx.events[&source].event.notes();
            let targets = self.idx.events[&target].event.notes();
            let pitch = targets[k].pitch;
            let paired = sources
                .iter()
                .filter(|n| n.pitch == pitch)
                .filter_map(|n| ties.get(&n.id));
            let standard = paired
                .zip(targets.iter().filter(|n| n.pitch == pitch))
                .all(|(id, n)| *id == n.id);
            self.ties.insert(
                from,
                if standard {
                    "~".into()
                } else {
                    format!("~({})", k + 1)
                },
            );
        }
    }
}
