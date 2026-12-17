use super::*;
use std::mem;

impl Lane<'_, '_> {
    pub(super) fn block(&mut self, cmd: Command, items: Vec<Item>) -> Parsed<()> {
        match cmd.name.as_str() {
            "at" => self.fixed(cmd, items),
            "grace" | "afterGrace" => self.graces(cmd, items),
            "tuplet" | "triplet" | "tremolo" => self.group(cmd, items),
            "onStaff" => {
                let staff = if let Some(index) = cmd.staff_index {
                    self.ctx.m.staves().nth(index as usize - 1)
                } else {
                    self.ctx.m.staves().find(|s| s.name == cmd.args[0])
                }
                .ok_or((cmd.at, "谱表不存在".into()))?
                .id;
                let saved = self.display;
                self.display = Some(staff);
                let count = self.history.len();
                self.sequence(items)?;
                self.display = saved;
                if self.history.len() == count {
                    return Err((cmd.at, "跨谱表范围内没有事件".into()));
                }
                Ok(())
            }
            "staff" | "voice" | "group" | "part" => {
                Err((cmd.at, "声部与谱表声明不能混在音符中".into()))
            }
            _ => {
                let begin = self.history.len();
                self.sequence(items)?;
                self.range(cmd, begin)
            }
        }
    }
    fn graces(&mut self, cmd: Command, items: Vec<Item>) -> Parsed<()> {
        if self.grace {
            return Err((cmd.at, "倚音不能嵌套".into()));
        }
        let saved = mem::take(&mut self.nodes);
        let pending = mem::take(&mut self.pending);
        self.grace = true;
        self.sequence(items)?;
        self.grace = false;
        if !self.pending.is_empty() || self.nodes.is_empty() {
            return Err((cmd.at, "倚音组内容不完整".into()));
        }
        self.pending = pending;
        let events = mem::replace(&mut self.nodes, saved)
            .into_iter()
            .map(|n| match n {
                Node::Event(e) => e,
                _ => unreachable!(),
            });
        if cmd.name == "grace" {
            self.before.extend(events);
        } else {
            self.last(cmd.at)?.after.extend(events);
        }
        Ok(())
    }
    fn group(&mut self, cmd: Command, items: Vec<Item>) -> Parsed<()> {
        if self.grace {
            return Err((cmd.at, "倚音不参与计时组".into()));
        }
        let outer = mem::take(&mut self.nodes);
        let nested = mem::replace(&mut self.in_group, true);
        self.sequence(items)?;
        self.in_group = nested;
        let children = mem::replace(&mut self.nodes, outer);
        let id = self.ctx.ids.alloc();
        let node = if cmd.name == "tremolo" {
            let mut it = children.into_iter();
            let (Some(Node::Event(a)), Some(Node::Event(b)), None) =
                (it.next(), it.next(), it.next())
            else {
                return Err((cmd.at, "双音震音须包含两个音组".into()));
            };
            Node::Tremolo(Tremolo {
                id,
                strokes: cmd.args[0].parse().unwrap(),
                events: [a, b],
            })
        } else {
            let (actual, normal) = if cmd.name == "triplet" {
                (3, 2)
            } else {
                (cmd.args[0].parse().unwrap(), cmd.args[1].parse().unwrap())
            };
            let unit = if let Some(v) = cmd.args.iter().find_map(|a| a.strip_prefix("unit=")) {
                header::positive(v).unwrap()
            } else {
                infer_unit(actual, &children).map_err(|e| (cmd.at, e))?
            };
            Node::Tuplet(Tuplet {
                id,
                actual,
                normal,
                unit,
                bracket: cmd
                    .args
                    .iter()
                    .find_map(|a| a.strip_prefix("bracket="))
                    .map(|v| v == "true"),
                children,
            })
        };
        self.nodes.push(node);
        Ok(())
    }
}
