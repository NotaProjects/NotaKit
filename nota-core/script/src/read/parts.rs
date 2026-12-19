use super::*;

fn instrument(args: &[String]) -> Option<String> {
    args.get(1)?.strip_prefix("instrument=").map(str::to_owned)
}

type Lines = Vec<(Voice, Vec<Item>)>;

pub(super) fn collect(m: &mut Music, ids: &mut Ids, list: Vec<Item>) -> Parsed<Lines> {
    let mut lines = vec![];
    let mut parts = Parts {
        m,
        ids,
        lines: &mut lines,
    };
    let mut list = list.into_iter().peekable();
    let mut groups = vec![];
    while list
        .peek()
        .is_some_and(|i| matches!(&i.kind, Kind::Cmd(c) if c.name == "group" && c.block.is_none()))
    {
        groups.push(list.next().unwrap().command()?);
    }
    let list: Vec<_> = list.collect();
    if list.first().is_some_and(|i| i.name() == "part") {
        let clef = parts.m.parts[0].staves[0].clef;
        parts.m.parts.clear();
        for item in list {
            let cmd = item.command()?;
            if cmd.name != "part" {
                return Err((cmd.at, "请把所有谱表放在分部内".into()));
            }
            let index = parts.part();
            parts.m.parts[index].instrument = instrument(&cmd.args);
            parts.m.parts[index].name = cmd.args[0].clone();
            let mut body = cmd.block.unwrap();
            let voice_order = if body.first().is_some_and(|i| i.name() == "voiceOrder") {
                Some(body.remove(0).command()?)
            } else {
                None
            };
            if body
                .first()
                .is_some_and(|i| matches!(i.name(), "staff" | "group"))
            {
                parts.level(body, false, Some(index))?;
            } else {
                let id = parts.ids.alloc();
                parts.m.parts[index].staves.push(Staff {
                    id,
                    name: String::new(),
                    clef,
                });
                parts.voices(index, id, body)?;
            }
            if let Some(order) = voice_order {
                let voices = &mut parts.m.parts[index].voices;
                let indices = order
                    .args
                    .iter()
                    .map(|s| header::positive(s).unwrap() as usize);
                let mut sorted = indices.clone().collect::<Vec<_>>();
                sorted.sort_unstable();
                if !sorted.into_iter().eq(1..=voices.len()) {
                    return Err((
                        order.at,
                        "声部顺序必须按编号列出分部内的全部声部，每个编号一次".into(),
                    ));
                }
                *voices = indices.map(|i| voices[i - 1].clone()).collect();
            }
        }
    } else if list
        .first()
        .is_some_and(|i| matches!(i.name(), "staff" | "group"))
    {
        parts.m.parts.clear();
        parts.level(list, false, None)?;
    } else {
        let id = parts.m.parts[0].staves[0].id;
        parts.m.parts[0].voices.clear();
        parts.voices(0, id, list)?;
    }
    let staff_ids: Vec<_> = parts.m.staves().map(|s| s.id).collect();
    for cmd in groups {
        let staves = cmd.args[1..]
            .iter()
            .map(|n| {
                let index = header::positive(n).unwrap() as usize - 1;
                staff_ids
                    .get(index)
                    .copied()
                    .ok_or((cmd.at, format!("谱表序号 {n} 超出范围")))
            })
            .collect::<Parsed<Vec<_>>>()?;
        parts.m.staff_groups.push(StaffGroup {
            id: parts.ids.alloc(),
            brace: cmd.args[0] == "brace",
            staves,
        });
    }
    Ok(lines)
}

struct Parts<'a> {
    m: &'a mut Music,
    ids: &'a mut Ids,
    lines: &'a mut Lines,
}
impl Parts<'_> {
    fn part(&mut self) -> usize {
        let i = self.m.parts.len();
        self.m.parts.push(Part {
            instrument: None,
            id: self.ids.alloc(),
            name: String::new(),
            staves: vec![],
            voices: vec![],
        });
        i
    }
    fn level(
        &mut self,
        list: Vec<Item>,
        brace: bool,
        owner: Option<usize>,
    ) -> Parsed<Vec<StaffId>> {
        let mut staves = vec![];
        let mut shared = None;
        for item in list {
            let at = item.at;
            let mut cmd = item.command()?;
            let contents = cmd.block.take().ok_or((at, "谱表定义需要花括号".into()))?;
            match cmd.name.as_str() {
                "staff" => {
                    let name = cmd.args[0].clone();
                    if !name.is_empty() && self.m.staves().any(|s| s.name == name) {
                        return Err((at, format!("谱表名称重复 {name}")));
                    }
                    let index = if let Some(owner) = owner {
                        owner
                    } else if brace {
                        *shared.get_or_insert_with(|| self.part())
                    } else {
                        self.part()
                    };
                    let id = self.ids.alloc();
                    self.m.parts[index].staves.push(Staff {
                        id,
                        name,
                        clef: header::parse_clef(&cmd.args[1]).unwrap(),
                    });
                    self.voices(index, id, contents)?;
                    staves.push(id);
                }
                "group" => {
                    let is_brace = cmd.args[0] == "brace";
                    let members = self.level(contents, is_brace, owner)?;
                    if members.len() < 2 {
                        return Err((at, "分组至少包含两条谱表".into()));
                    }
                    staves.extend(&members);
                    self.m.staff_groups.push(StaffGroup {
                        id: self.ids.alloc(),
                        brace: is_brace,
                        staves: members,
                    });
                }
                _ => return Err((at, "谱表级只能放 !staff 或 !group".into())),
            }
        }
        Ok(staves)
    }
    fn voices(&mut self, i: usize, staff: StaffId, list: Vec<Item>) -> Parsed<()> {
        if list.len() == 1 && list[0].name() == "noVoice" {
            return Ok(());
        }
        if list.first().is_some_and(|i| i.name() == "voice") {
            for item in list {
                if item.name() != "voice" {
                    return Err((item.at, "请把所有音符放在声部内".into()));
                }
                let cmd = item.command()?;
                let name = cmd.args[0].clone();
                self.line(i, staff, name, instrument(&cmd.args), cmd.block.unwrap());
            }
        } else {
            self.line(i, staff, String::new(), None, list);
        }
        Ok(())
    }
    fn line(
        &mut self,
        i: usize,
        staff: StaffId,
        name: String,
        instrument: Option<String>,
        items: Vec<Item>,
    ) {
        let voice = Voice {
            instrument,
            id: self.ids.alloc(),
            staff,
            name,
        };
        self.m.parts[i].voices.push(voice.clone());
        self.lines.push((voice, items));
    }
}
