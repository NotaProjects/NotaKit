use super::*;

impl Lane<'_, '_> {
    pub(super) fn mark(&mut self, kind: MarkKind) {
        self.ctx.m.marks.push(Mark {
            id: self.ctx.ids.alloc(),
            kind,
        });
    }
    pub(super) fn point(&mut self, cmd: Command, anchor: Anchor) {
        if let Some(order) = cmd.order {
            self.ctx.ordered.push((self.ctx.m.marks.len(), order));
        }
        self.mark(MarkKind::Point {
            scope: cmd
                .scope
                .unwrap_or_else(|| rules::scope(&cmd.name, &self.voice)),
            anchor,
            name: cmd.name,
            args: cmd.args,
        });
    }
    pub(super) fn lyrics(&mut self, cmd: Command, start: EventId, end: Option<EventId>) {
        for (i, text) in cmd.args.into_iter().enumerate() {
            if !text.is_empty() {
                self.mark(MarkKind::Lyric {
                    start,
                    end,
                    verse: cmd.lyric.verse.unwrap_or(i as u16 + 1),
                    text,
                    position: cmd.lyric.position.clone(),
                });
            }
        }
    }
    pub(super) fn fixed(&mut self, cmd: Command, mut items: Vec<Item>) -> Parsed<()> {
        let fail = || {
            (
                cmd.at,
                "!at 只接受一个记号，例如小节开头的 !at(1/4){!mf} 或音符前的 !at(before,global){!mf}".into(),
            )
        };
        if items.len() != 1 {
            return Err(fail());
        }
        let mut inner = items.pop().unwrap().command()?;
        if inner.block.is_some() {
            return Err(fail());
        }
        if cmd.order.is_some() && rules::navigation(&inner.name) {
            return Err(fail());
        }
        inner.order = cmd.order;
        let pos = cmd.args[0].as_str();
        if let Some(scope) = cmd.args.get(1) {
            let scope = match scope.as_str() {
                "global" => Scope::Global,
                "voice" => Scope::Voice(self.voice.id),
                "staff" => Scope::Staff(self.voice.staff),
                s => {
                    let i = s
                        .strip_prefix("staff=")
                        .and_then(header::positive)
                        .ok_or_else(fail)?;
                    Scope::Staff(self.ctx.m.staves().nth(i as usize - 1).ok_or_else(fail)?.id)
                }
            };
            if rules::navigation(&inner.name) {
                return Err(fail());
            }
            inner.scope = Some(scope);
        }
        if matches!(pos, "before" | "after" | "start" | "end") {
            if rules::navigation(&inner.name)
                || matches!(
                    inner.name.as_str(),
                    "hidden" | "finger" | "head" | "lyric" | "courtesy" | "accidental"
                )
            {
                return Err(fail());
            }
            let anchor = match pos {
                "before" => {
                    self.pending.push(inner);
                    return Ok(());
                }
                "after" => Anchor::After(self.last(cmd.at)?.id),
                "start" => Anchor::Start(self.measure(cmd.at)?.id),
                _ => Anchor::End(self.measure(cmd.at)?.id),
            };
            self.point(inner, anchor);
            return Ok(());
        }
        if self.in_group
            || self.grace
            || !self.nodes.is_empty()
            || self.vacant.is_some()
            || (!rules::fixed(&inner.name) && inner.scope.is_none())
        {
            return Err(fail());
        }
        let time = if cmd.args[0] == "0" {
            Fraction::ZERO
        } else {
            let (num, den) = cmd.args[0].split_once('/').ok_or_else(fail)?;
            Fraction::new(
                num.parse().map_err(|_| fail())?,
                den.parse().map_err(|_| fail())?,
            )
            .map_err(|e| (cmd.at, e))?
        };
        let anchor = Anchor::Fixed(self.measure(cmd.at)?.id, time);
        if rules::navigation(&inner.name) {
            self.ctx.nav.push((inner, anchor));
        } else {
            self.point(inner, anchor);
        }
        Ok(())
    }
    pub(super) fn endpoint(&mut self, mut cmd: Command) -> Parsed<()> {
        if cmd.name == "end" {
            let (open, begin) = self
                .spans
                .remove(&cmd.args[0])
                .ok_or((cmd.at, "找不到范围起点".into()))?;
            return self.range(open, begin);
        }
        let at = cmd.at;
        let label = if cmd.name == "start" {
            cmd.name = cmd.args.remove(0);
            cmd.args.remove(0)
        } else {
            cmd.lyric.until.take().unwrap()
        };
        if self
            .spans
            .insert(label, (cmd, self.history.len()))
            .is_some()
        {
            return Err((at, "范围标识重复".into()));
        }
        Ok(())
    }
    pub(super) fn range(&mut self, cmd: Command, begin: usize) -> Parsed<()> {
        let at = cmd.at;
        let name = &cmd.name;
        let include_grace =
            matches!(name.as_str(), "slur" | "glissando" | "circle" | "bracket") || self.grace;
        let mut segment = self.history[begin..]
            .iter()
            .filter(|(_, grace)| include_grace || !*grace);
        let start = segment.next().ok_or((at, "范围内没有音符".into()))?.0;
        let end = segment.next_back().map_or(start, |(id, _)| *id);
        if name == "lyric" {
            self.lyrics(cmd, start, (start != end).then_some(end));
        } else {
            if let Some(order) = cmd.order {
                self.ctx.ordered.push((self.ctx.m.marks.len(), order));
            }
            self.mark(MarkKind::Range {
                name: cmd.name,
                args: cmd.args,
                start,
                end,
            });
        }
        Ok(())
    }
}

impl Context<'_> {
    // Destinations may occur after the referring directive or in another voice.
    pub(super) fn resolve_navigation(&mut self) -> Parsed<()> {
        let mut targets = BTreeMap::new();
        let mut marks = vec![];
        for (cmd, anchor) in self.nav.drain(..) {
            let id = self.ids.alloc();
            if matches!(cmd.name.as_str(), "segno" | "coda") {
                let key = (cmd.name.clone(), cmd.args.first().cloned());
                if targets.insert(key, id).is_some() {
                    return Err((cmd.at, "请为多个跳转目标指定不同名称".into()));
                }
            }
            marks.push((id, cmd, anchor));
        }
        for (id, cmd, anchor) in marks {
            let find = |kind: &str, label: Option<&String>| {
                targets
                    .get(&(kind.into(), label.cloned()))
                    .copied()
                    .ok_or((cmd.at, format!("找不到 !{kind} 目标")))
            };
            let destination = |i: usize| cmd.args.get(i).filter(|_| !cmd.default_destinations[i]);
            let target = if cmd.name.starts_with("ds") {
                Some(find("segno", destination(0))?)
            } else {
                None
            };
            let coda = if cmd.name.ends_with("Coda") {
                Some(find(
                    "coda",
                    destination(usize::from(cmd.name == "dsAlCoda")),
                )?)
            } else {
                None
            };
            let label = if matches!(cmd.name.as_str(), "segno" | "coda") {
                cmd.args.first().cloned()
            } else {
                None
            };
            self.m.marks.push(Mark {
                id,
                kind: MarkKind::Navigation {
                    anchor,
                    name: cmd.name,
                    label,
                    target,
                    coda,
                },
            });
        }
        Ok(())
    }
}
