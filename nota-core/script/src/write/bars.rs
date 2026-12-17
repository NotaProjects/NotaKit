use super::*;

fn line(kind: Barline, multiple: bool) -> String {
    match kind {
        Barline::Omitted => String::new(),
        Barline::Single => "|".into(),
        Barline::Double => "||".into(),
        Barline::Final => "|]".into(),
        Barline::Dashed => "!dashedBar".into(),
        Barline::Hidden => "!hiddenBar".into(),
        Barline::Repeat { start, end } => {
            let mut s = match end {
                None => "|".to_string(),
                Some(2) if !multiple => ":|".to_string(),
                Some(count) => format!(":|x{count}"),
            };
            if start {
                s.push(':');
            }
            s
        }
    }
}

impl Writer<'_> {
    fn terminal(&self, v: VoiceId, i: usize) -> bool {
        !self.inside.contains(&(v, i))
    }
    pub(super) fn host(&self, i: usize, scope: Scope, end: bool) -> Result<VoiceId> {
        let bar = &self.m.measures[i];
        let valid = |v: &Voice| match scope {
            Scope::Global => true,
            Scope::Voice(voice) => voice == v.id,
            Scope::Staff(staff) => staff == v.staff,
        };
        let visible = |v: &Voice| self.terminal(v.id, i + usize::from(end));
        self.m
            .voices()
            .find(|v| valid(v) && visible(v) && bar.voices.contains_key(&v.id))
            .or_else(|| {
                if matches!(scope, Scope::Staff(_)) {
                    self.m
                        .voices()
                        .find(|v| valid(v) && visible(v))
                        .or_else(|| {
                            self.m
                                .voices()
                                .find(|v| visible(v) && bar.voices.contains_key(&v.id))
                        })
                } else {
                    None
                }
            })
            .map(|v| v.id)
            .ok_or_else(|| {
                format!(
                    "第 {} 小节找不到能写出该记号的声部，请保留结构化草稿",
                    i + 1
                )
            })
    }

    pub(super) fn boundaries(&mut self) -> Result<()> {
        for g in &self.m.groups {
            for i in self.ids[&g.start] + 1..=self.ids[&g.end] {
                self.inside.insert((g.voice, i));
            }
        }
        // 组内记号要能按原位置写出，包括横跨房号、固定拍位和范围端点。
        let mut edges = BTreeSet::new();
        let mut before = BTreeSet::new();
        let mut after = BTreeSet::new();
        for mark in &self.m.marks {
            match &mark.kind {
                MarkKind::Ending { start, end, .. } => {
                    edges.extend([*start, *end]);
                }
                MarkKind::Range { start, end, .. } => {
                    before.insert(*start);
                    after.insert(*end);
                }
                MarkKind::Point { anchor, .. } | MarkKind::Navigation { anchor, .. } => {
                    match anchor {
                        Anchor::Before(e) => {
                            before.insert(*e);
                        }
                        Anchor::After(e) => {
                            after.insert(*e);
                        }
                        Anchor::Fixed(m, _) | Anchor::Start(m) | Anchor::End(m) => {
                            let i = self.ids[m];
                            edges.extend([self.m.boundaries[i].id, self.m.boundaries[i + 1].id]);
                        }
                    }
                }
                _ => {}
            }
        }
        for g in &self.m.groups {
            let (a, b) = (self.ids[&g.start], self.ids[&g.end]);
            // 有独立内容的小节要逐个写出，分组只声明一次。
            let expanded = (a..=b).any(|i| {
                let bar = &self.m.measures[i];
                let boundary = &self.m.boundaries[i];
                matches!(&bar.voices[&g.voice][0],Node::Event(e) if e.hidden || e.staff.is_some() || (i>a && before.contains(&e.id)) || (i<b && after.contains(&e.id)))
                    || i > a
                        && (edges.contains(&boundary.id) || bar.number.is_some()
                            || bar.key.is_some()
                            || bar.meter.is_some()
                            || bar.pickup
                            || (!matches!(boundary.line, Barline::Omitted | Barline::Single)
                                || boundary.flow != Flow::Auto)
                                && !bar.voices.keys().any(|v| self.terminal(*v, i)))
            });
            if expanded {
                for i in a + 1..=b {
                    self.inside.remove(&(g.voice, i));
                }
                let name = match g.kind {
                    BarGroupKind::MultiRest => "multiRest",
                    BarGroupKind::RepeatBars => "repeatBars",
                };
                self.bars
                    .entry((g.voice, a))
                    .or_default()
                    .fields
                    .push(format!("!groupBars({name},{})", b - a + 1));
                continue;
            }
            self.spans.insert((g.voice, a), (g.kind, b));
        }
        let multiple = self
            .m
            .marks
            .iter()
            .filter_map(|mark| match &mark.kind {
                MarkKind::Ending { end, passes, .. } if passes.iter().any(|p| *p > 1) => Some(*end),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        for (i, b) in self.m.boundaries.iter().enumerate() {
            let outside = i == 0 || i == self.m.measures.len();
            let regular = matches!(b.line, Barline::Omitted | Barline::Single);
            if regular && !outside && b.flow == Flow::Auto {
                continue;
            }
            if b.line == Barline::Omitted && outside {
                continue;
            }
            let v=self.m.voices().find(|v|self.terminal(v.id,i))
                .ok_or_else(||format!("第 {i} 小节后的特殊边界在所有声部都位于跨小节组内，请保留结构化草稿或先处理分组"))?.id;
            let mut text = line(b.line, multiple.contains(&b.id));
            if b.flow != Flow::Auto {
                if text.is_empty() {
                    text.push('|');
                }
                text.push_str(if b.flow == Flow::Line {
                    " !lineBreak"
                } else {
                    " !pageBreak"
                });
            }
            self.lines.insert((v, i), text);
        }
        for (i, b) in self.m.measures.iter().enumerate() {
            if b.number.is_none() && b.key.is_none() && b.meter.is_none() && !b.pickup {
                continue;
            }
            let v = self.host(i, Scope::Global, false)?;
            let bar = self.bars.entry((v, i)).or_default();
            if let Some(number) = &b.number {
                bar.fields
                    .push(call("barNumber", std::slice::from_ref(number))?);
            }
            if let Some(key) = &b.key {
                let cancel = if b.cancel { ",cancel=true" } else { "" };
                bar.fields.push(format!("!toKey({key}{cancel})"));
            }
            if let Some(meter) = &b.meter {
                bar.fields
                    .push(format!("!toTime({})", header::meter_name(meter)));
            }
            if b.pickup {
                bar.fields.push("!pickup".into());
            }
        }
        for mark in &self.m.marks {
            let MarkKind::Ending { start, end, passes } = &mark.kind else {
                continue;
            };
            let pos = |id| {
                self.m
                    .boundaries
                    .iter()
                    .position(|b| b.id == id)
                    .ok_or("找不到房号边界")
            };
            let (a, b) = (pos(*start)?, pos(*end)?);
            let v = self
                .m
                .voices()
                .filter(|v| self.terminal(v.id, a) && self.terminal(v.id, b))
                .min_by_key(|v| !self.m.measures[a].voices.contains_key(&v.id))
                .ok_or("房号两个端点缺少共同的可写声部")?
                .id;
            let passes = passes
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(",");
            if self
                .bars
                .entry((v, a))
                .or_default()
                .ending
                .replace(format!("[{passes}"))
                .is_some()
            {
                return Err("房号不能嵌套".into());
            }
            self.bars.entry((v, b - 1)).or_default().close = true;
        }
        Ok(())
    }

    // 一个跨小节记号可以写出首个成员的前置记号、末个成员的后置记号。
    // 其余记号不能直接挪到这两端。
    pub(super) fn group_marks(&mut self) -> Result<()> {
        for (&(v, start), &(_, end)) in &self.spans {
            let member = |i: usize| match &self.m.measures[i].voices[&v][0] {
                Node::Event(e) => e.id,
                _ => unreachable!(),
            };
            let first = member(start);
            if self
                .marks
                .get(&first)
                .is_some_and(|d| d.close > 0 || !d.after.is_empty())
            {
                return Err(format!("第 {} 小节的后置记号位于跨小节组内", start + 1));
            }
            if let Some(last) = self.marks.remove(&member(end)) {
                if !last.open.is_empty() || !last.before.is_empty() {
                    return Err(format!("第 {} 小节的前置记号位于跨小节组内", end + 1));
                }
                let d = self.marks.entry(first).or_default();
                d.after = last.after;
                d.close = last.close;
            }
        }
        Ok(())
    }
    pub(super) fn lane(&self, voice: &Voice) -> Result<String> {
        let v = voice.id;
        let n = self.m.measures.len();
        let mut i = 0;
        let mut out = vec![];
        while i < n {
            if let Some(l) = self.lines.get(&(v, i)) {
                out.push(l.clone());
            } else if i > 0 {
                out.push("|".into());
            }
            let b = &self.m.measures[i];
            if let Some(bar) = self.bars.get(&(v, i)) {
                if let Some(open) = &bar.ending {
                    out.push(open.clone());
                }
                out.extend(bar.fields.iter().cloned());
                out.extend(bar.at.iter().cloned());
            }
            let body = match b.voices.get(&v) {
                None => "!absent".into(),
                Some(nodes) if nodes.is_empty() => "!empty".into(),
                Some(nodes) => {
                    if let Some(&(kind, end)) = self.spans.get(&(v, i)) {
                        let head = if kind == BarGroupKind::MultiRest {
                            "multiRest"
                        } else {
                            "repeatBars"
                        };
                        let cmd = format!("!{head}({})", end - i + 1);
                        let Node::Event(e) = &nodes[0] else {
                            return Err("跨小节组成员不是整小节事件".into());
                        };
                        for j in i + 1..=end {
                            let Node::Event(other) = &self.m.measures[j].voices[&v][0] else {
                                return Err("跨小节分组无效".into());
                            };
                            if other.hidden
                                || other.staff != e.staff
                                || self.marks.contains_key(&other.id)
                            {
                                return Err(format!(
                                    "第 {} 小节的独立标记无法在 !{head} 内写出",
                                    j + 1
                                ));
                            }
                        }
                        i = end;
                        self.event(e, Some(cmd))?
                    } else {
                        self.nodes(nodes)?
                    }
                }
            };
            out.push(body);
            if let Some(bar) = self.bars.get(&(v, i)) {
                out.extend(bar.tail.iter().cloned());
                if bar.close {
                    out.last_mut().unwrap().push(']');
                }
            }
            i += 1;
        }
        if let Some(line) = self.lines.get(&(v, n)) {
            out.push(line.clone());
        }
        Ok(out.join(" "))
    }
}
