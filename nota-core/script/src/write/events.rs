use super::*;

fn decorate(d: Option<&Decoration>, body: String) -> String {
    let Some(d) = d else { return body };
    let mut out = String::new();
    for (_, open) in &d.open {
        out.push_str(open);
        out.push('{');
    }
    for cmd in &d.before {
        out.push_str(cmd);
        out.push(' ');
    }
    out.push_str(&body);
    for cmd in &d.after {
        out.push(' ');
        out.push_str(cmd);
    }
    out.push_str(&"}".repeat(d.close));
    out
}
impl Writer<'_> {
    pub(super) fn nodes(&self, nodes: &[Node]) -> Result<String> {
        let mut text = vec![];
        for node in nodes {
            text.push(match node {
                Node::Event(e) => self.event(e, None)?,
                Node::Tremolo(t) => {
                    let (a, b) = (
                        self.event(&t.events[0], None)?,
                        self.event(&t.events[1], None)?,
                    );
                    decorate(
                        self.groups.get(&t.id.0),
                        format!("!tremolo({}){{{a} {b}}}", t.strokes),
                    )
                }
                Node::Tuplet(t) => {
                    let mut args = Vec::new();
                    let explicit_unit = t.unit != infer_unit(t.actual, &t.children)?;
                    let head = if (t.actual, t.normal) == (3, 2) && !explicit_unit {
                        "triplet"
                    } else {
                        args.extend([t.actual.to_string(), t.normal.to_string()]);
                        "tuplet"
                    };
                    if explicit_unit {
                        args.push(format!("unit={}", t.unit));
                    }
                    if let Some(bracket) = t.bracket {
                        args.push(format!("bracket={bracket}"));
                    }
                    let name = if args.is_empty() {
                        format!("!{head}")
                    } else {
                        format!("!{head}({})", args.join(","))
                    };
                    decorate(
                        self.groups.get(&t.id.0),
                        format!("{name}{{{}}}", self.nodes(&t.children)?),
                    )
                }
            });
        }
        Ok(text.join(" "))
    }

    pub(super) fn event(&self, e: &Event, replacement: Option<String>) -> Result<String> {
        let mut parts = vec![];
        if !e.before.is_empty() {
            parts.push(self.grace("grace", &e.before)?);
        }
        if e.hidden {
            parts.push("!hidden".into());
        }
        let mut token = replacement.unwrap_or_else(|| self.token(e));
        if let Some(staff) = e.staff {
            let name = self.staff[&staff];
            let name = if name.is_empty() {
                format!(
                    "index={}",
                    self.m.staves().position(|s| s.id == staff).unwrap() + 1
                )
            } else {
                label(name)
            };
            token = format!("!onStaff({name}){{{token}}}");
        }
        parts.push(decorate(self.marks.get(&e.id), token));
        if !e.after.is_empty() {
            parts.push(self.grace("afterGrace", &e.after)?);
        }
        Ok(parts.join(" "))
    }
    fn grace(&self, name: &str, events: &[Event]) -> Result<String> {
        let inner = events
            .iter()
            .map(|e| self.event(e, None))
            .collect::<Result<Vec<_>>>()?
            .join(" ");
        Ok(decorate(
            self.groups.get(&events[0].id.0),
            format!("!{name}{{{inner}}}"),
        ))
    }
    fn token(&self, e: &Event) -> String {
        use EventKind::*;
        let mut prefix = vec![];
        let mut tie = String::new();
        let mut text = match &e.kind {
            Rest => "R".into(),
            Rhythm => "X".into(),
            Blank | BlankBar => "_".into(),
            Skip => "!skip".into(),
            BarRest => "!barRest".into(),
            RepeatBar => "!repeatBar".into(),
            RepeatBeat => "!repeatBeat".into(),
            Chord(notes) => {
                let mut pitches = vec![];
                for (i, n) in notes.iter().enumerate() {
                    let p = n.pitch;
                    let symbol = ["bb", "b", "", "#", "##"][(p.alter + 2) as usize];
                    let k = i + 1;
                    if let Some((name, _)) = rules::HEADS.iter().find(|(_, head)| *head == n.head) {
                        prefix.push(if i == 0 {
                            format!("!head({name})")
                        } else {
                            format!("!head({name},note={k})")
                        });
                    }
                    let symbol = match n.accidental {
                        Accidental::Force if p.alter == 0 => "n",
                        Accidental::Force => {
                            let param = if i == 0 {
                                String::new()
                            } else {
                                format!(",note={k}")
                            };
                            prefix.push(format!("!accidental(\"{symbol}\"{param})"));
                            symbol
                        }
                        Accidental::Courtesy => {
                            prefix.push(if i == 0 {
                                "!courtesy".into()
                            } else {
                                format!("!courtesy(note={k})")
                            });
                            symbol
                        }
                        Accidental::Auto => symbol,
                    };
                    let mut value = format!("{}{symbol}{}", p.step, p.octave);
                    if let Some(dest) = self.ties.get(&n.id) {
                        if notes.len() == 1 {
                            tie = format!(" {dest}");
                        } else {
                            value.push_str(dest);
                        }
                    }
                    pitches.push(value);
                }
                if pitches.len() == 1 {
                    pitches.pop().unwrap()
                } else {
                    format!("<{}>", pitches.join(" "))
                }
            }
        };
        if let Some(d) = e.duration {
            if d != Duration::default() || matches!(e.kind, Blank | Skip) {
                text.push_str(&format!("/{}{}", d.unit, ".".repeat(d.dots as usize)));
            }
        }
        text.push_str(&tie);
        prefix.push(text);
        prefix.join(" ")
    }
}
