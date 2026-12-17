use super::*;
use std::mem;

impl Lane<'_, '_> {
    pub(super) fn measure(&mut self, at: usize) -> Parsed<&mut Measure> {
        self.needs_measure.get_or_insert(at);
        if self.pos >= 65535 {
            return Err((at, "单曲小节数超限".into()));
        }
        let c = &mut *self.ctx;
        if c.m.measures.len() == self.pos {
            c.m.measures.push(Measure::new(c.ids.alloc()));
        }
        while c.m.boundaries.len() < self.pos + 2 {
            c.m.boundaries.push(Boundary::new(c.ids.alloc()));
        }
        Ok(&mut c.m.measures[self.pos])
    }
    pub(super) fn flush(&mut self) -> Parsed<()> {
        for cmd in mem::take(&mut self.pending) {
            if cmd.name != "space" {
                return Err((cmd.at, format!("!{} 缺少后续事件", cmd.name)));
            }
            let id = self.measure(cmd.at)?.id;
            self.point(cmd, Anchor::End(id));
        }
        if !self.before.is_empty() {
            return Err((self.needs_measure.unwrap_or(0), "倚音缺少主音".into()));
        }
        if !self.nodes.is_empty() || self.vacant.is_some() {
            if self.vacant != Some(true) {
                self.ctx.m.measures[self.pos]
                    .voices
                    .insert(self.voice.id, mem::take(&mut self.nodes));
            }
            self.vacant = None;
            self.pos += 1;
            self.needs_measure = None;
        } else if let Some(at) = self.needs_measure {
            return Err((at, "小节缺少内容，空小节请写 !empty".into()));
        }
        Ok(())
    }

    pub(super) fn multiple(&mut self, cmd: Command) -> Parsed<()> {
        if self.in_group || self.grace || !self.nodes.is_empty() || self.vacant.is_some() {
            return Err((cmd.at, "跨小节记号应独占计时内容".into()));
        }
        let n = header::positive(cmd.args.last().unwrap()).unwrap() as usize;
        let expanded = cmd.name == "groupBars";
        let rest = if expanded {
            cmd.args[0] == "multiRest"
        } else {
            cmd.name == "multiRest"
        };
        let kind = if rest {
            BarGroupKind::MultiRest
        } else {
            BarGroupKind::RepeatBars
        };
        self.bar_groups
            .push((self.pos, self.pos + n - 1, kind, cmd.at));
        if expanded {
            return Ok(());
        }
        for i in 0..n {
            if i > 0 {
                self.flush()?;
            }
            let kind = if rest {
                EventKind::BarRest
            } else {
                EventKind::RepeatBar
            };
            let event = Event::new(self.ctx.ids.alloc(), kind, None);
            self.push(cmd.at, event, vec![])?;
        }
        Ok(())
    }
    pub(super) fn line(&mut self, at: usize, line: Barline, implicit: bool) -> Parsed<()> {
        if self.in_group || self.grace {
            return Err((at, "计时组和倚音不能跨小节".into()));
        }
        self.flush()?;
        self.closed = false;
        let c = &mut *self.ctx;
        if c.m.boundaries.is_empty() {
            c.m.boundaries.push(Boundary::new(c.ids.alloc()));
        }
        let b = &mut c.m.boundaries[self.pos];
        let pos = (self.pos, "line");
        let conflict = || conflict(c.declared.get(&pos), at, "小节线");
        use Barline::*;
        b.line = match (b.line, line) {
            (Omitted | Single, v) => v,
            (v, Single) => v,
            (
                Repeat {
                    start: a,
                    end: left,
                },
                Repeat {
                    start: b,
                    end: right,
                },
            ) => {
                let old_implicit = c.repeats.get(&self.pos).is_some_and(|(_, v)| *v);
                if left.is_some() && right.is_some() && left != right && !old_implicit && !implicit
                {
                    return Err(conflict());
                }
                Repeat {
                    start: a || b,
                    end: if old_implicit {
                        right.or(left)
                    } else {
                        left.or(right)
                    },
                }
            }
            (v, w) if v == w => v,
            _ => return Err(conflict()),
        };
        if line != Single {
            c.declared.insert(pos, at);
        }
        if matches!(line, Repeat { end: Some(_), .. })
            && (!implicit || !c.repeats.contains_key(&self.pos))
        {
            c.repeats.insert(self.pos, (at, implicit));
        }
        Ok(())
    }
    pub(super) fn open(&mut self, at: usize, passes: Vec<u16>) -> Parsed<()> {
        if self.in_group
            || self.grace
            || self.ending.is_some()
            || !self.nodes.is_empty()
            || self.vacant.is_some()
        {
            return Err((at, "房号应从小节开头开始且不能嵌套".into()));
        }
        self.ending = Some((self.pos, passes, at));
        Ok(())
    }
    pub(super) fn close(&mut self, at: usize) -> Parsed<()> {
        let Some((pos, passes, _)) = self.ending.take() else {
            return Err((at, "缺少房号起点".into()));
        };
        if self.in_group || self.grace || self.nodes.is_empty() && self.vacant.is_none() {
            return Err((at, "房号须以完整小节结束".into()));
        }
        let start = self.ctx.m.boundaries[pos].id;
        let end = self.ctx.m.boundaries[self.pos + 1].id;
        self.closed = true;
        for m in &self.ctx.m.marks {
            if let MarkKind::Ending {
                start: a,
                end: b,
                passes: prev,
            } = &m.kind
            {
                if *a == start && *b == end {
                    return if *prev == passes {
                        Ok(())
                    } else {
                        Err((at, "同一区间房号冲突".into()))
                    };
                }
            }
        }
        self.mark(MarkKind::Ending { start, end, passes });
        Ok(())
    }

    pub(super) fn property(&mut self, cmd: Command) -> Parsed<()> {
        let at = cmd.at;
        if self.in_group || self.grace || !self.nodes.is_empty() || self.vacant.is_some() {
            return Err((at, "小节声明应放在小节起点".into()));
        }
        self.measure(at)?;
        let c = &mut *self.ctx;
        let m = &mut c.m.measures[self.pos];
        let key = match cmd.name.as_str() {
            "empty" | "absent" => {
                if !self.ties.is_empty() {
                    return Err((at, "延音不能跨越空小节或缺席".into()));
                }
                self.vacant = Some(cmd.name == "absent");
                return Ok(());
            }
            "barNumber" => {
                if m.number.as_ref().is_some_and(|n| n != &cmd.args[0]) {
                    return Err(conflict(
                        c.declared.get(&(self.pos, "number")),
                        at,
                        "小节编号",
                    ));
                }
                m.number = Some(cmd.args[0].clone());
                "number"
            }
            "pickup" => {
                m.pickup = true;
                return Ok(());
            }
            "lineBreak" | "pageBreak" => {
                let b = &mut c.m.boundaries[self.pos];
                let flow = if cmd.name == "lineBreak" {
                    Flow::Line
                } else {
                    Flow::Page
                };
                if b.flow != Flow::Auto && b.flow != flow {
                    return Err(conflict(
                        c.declared.get(&(self.pos, "flow")),
                        at,
                        "断行或换页",
                    ));
                }
                b.flow = flow;
                "flow"
            }
            _ if self.pos == 0 => return Err((at, "首小节调号和拍号请移到谱首".into())),
            "toKey" => {
                let cancel = cmd.args.get(1).is_some_and(|s| s == "cancel=true");
                if m.key
                    .as_ref()
                    .is_some_and(|k| k != &cmd.args[0] || m.cancel != cancel)
                {
                    return Err(conflict(c.declared.get(&(self.pos, "key")), at, "调号"));
                }
                m.key = Some(cmd.args[0].clone());
                m.cancel = cancel;
                "key"
            }
            _ => {
                let value = header::parse_meter(&cmd.args[0]);
                if m.meter.is_some() && m.meter != value {
                    return Err(conflict(c.declared.get(&(self.pos, "time")), at, "拍号"));
                }
                m.meter = value;
                "time"
            }
        };
        c.declared.insert((self.pos, key), at);
        Ok(())
    }
}

impl Context<'_> {
    // 房号与反复次数可能分属不同声部，所有声部读完才推断省略次数。
    pub(super) fn resolve_repeats(&mut self) -> Parsed<()> {
        let endings = self
            .m
            .marks
            .iter()
            .filter_map(|mark| match &mark.kind {
                MarkKind::Ending { end, passes, .. } => Some((*end, *passes.iter().max()?)),
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();
        for (&i, &(at, implicit)) in &self.repeats {
            if !implicit {
                continue;
            }
            let b = &mut self.m.boundaries[i];
            if let (Some(last), Barline::Repeat { end, .. }) = (endings.get(&b.id), &mut b.line) {
                *end = Some(last.checked_add(1).ok_or((at, "反复遍次超限".into()))?);
            }
        }
        Ok(())
    }
}

fn conflict(other: Option<&usize>, at: usize, what: &str) -> Failure {
    (
        at,
        format!(
            "{what}与前面的声明冲突（字节位置 {}）",
            other.copied().unwrap_or(0)
        ),
    )
}
