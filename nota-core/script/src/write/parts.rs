use super::*;

fn instrument(id: &Option<String>) -> String {
    id.as_ref()
        .map(|s| format!(",instrument={s}"))
        .unwrap_or_default()
}

fn voice_order(part: &Part) -> Vec<usize> {
    let mut grouped = part.voices.iter().enumerate().collect::<Vec<_>>();
    grouped.sort_by_key(|(_, voice)| part.staves.iter().position(|s| s.id == voice.staff));
    let mut positions = vec![0; grouped.len()];
    for (position, (original, _)) in grouped.into_iter().enumerate() {
        positions[original] = position + 1;
    }
    positions
}

impl Writer<'_> {
    pub(super) fn parts(&self) -> Result<String> {
        let m = self.m;
        let staves = m.ordered_staves()?;
        let mut order = BTreeMap::new();
        for (i, staff) in staves.iter().enumerate() {
            order.insert(staff.id, i);
        }
        // 嵌套括号可交错显示不同分部，但不能改变分部顺序或同一分部内的谱表顺序。
        if m.parts
            .iter()
            .any(|p| !voice_order(p).into_iter().is_sorted())
            || !m.parts.iter().map(|p| order[&p.staves[0].id]).is_sorted()
            || m.parts
                .iter()
                .any(|p| !p.staves.iter().map(|s| order[&s.id]).is_sorted())
        {
            return self.explicit_parts();
        }
        let groups = m.staff_groups.iter().rev();
        let mut intervals = vec![];
        for g in groups {
            let left = staves
                .iter()
                .position(|s| s.id == g.staves[0])
                .ok_or("谱表分组起点不存在")?;
            let right = left + g.staves.len();
            if !staves
                .iter()
                .skip(left)
                .take(g.staves.len())
                .map(|s| s.id)
                .eq(g.staves.iter().copied())
            {
                return self.explicit_parts();
            }
            intervals.push((left, right, g));
        }
        intervals.sort_by_key(|(a, b, _)| (*a, std::cmp::Reverse(*b)));
        // 嵌套写法按右括号出现的顺序收集分组。
        let mut closing = intervals.clone();
        closing.sort_by_key(|(a, b, _)| (*b, std::cmp::Reverse(*a)));
        if !closing
            .iter()
            .map(|(_, _, g)| g.id)
            .eq(m.staff_groups.iter().map(|g| g.id))
        {
            return self.explicit_parts();
        }
        let mut stack = vec![];
        let mut ownership = BTreeMap::new();
        let mut parts = BTreeMap::new();
        let mut result = vec![];
        for (i, staff) in staves.iter().enumerate() {
            let mut out = String::new();
            for &(a, b, g) in intervals.iter().filter(|(a, _, _)| *a == i) {
                if stack.last().is_some_and(|(_, end, _)| *end < b) {
                    return self.explicit_parts();
                }
                stack.push((a, b, g));
                out.push_str(if g.brace {
                    "!group(brace){"
                } else {
                    "!group(bracket){"
                });
            }
            // A direct brace parent is the only way to express a shared part.
            let p = m
                .parts
                .iter()
                .find(|p| p.staves.iter().any(|s| s.id == staff.id))
                .unwrap();
            let owner = stack
                .last()
                .filter(|(_, _, g)| g.brace)
                .map_or(staff.id.0, |(_, _, g)| g.id.0);
            if p.instrument.is_some()
                || !p.name.is_empty()
                || ownership
                    .insert(owner, p.id)
                    .is_some_and(|prev| prev != p.id)
                || parts.insert(p.id, owner).is_some_and(|prev| prev != owner)
            {
                return self.explicit_parts();
            }
            out.push_str(&self.staff_body(p, staff, staves.len() == 1)?);
            while stack.last().is_some_and(|(_, end, _)| *end == i + 1) {
                out.push('}');
                stack.pop();
            }
            result.push(out);
        }
        Ok(result.join(" "))
    }

    // 分部归属与谱表括号独立。显式分部按原顺序写出，跨分部的括号引用谱表序号。
    fn explicit_parts(&self) -> Result<String> {
        let mut out = Vec::new();
        let indices: BTreeMap<_, _> = self
            .m
            .staves()
            .enumerate()
            .map(|(i, s)| (s.id, i + 1))
            .collect();
        for g in &self.m.staff_groups {
            let kind = if g.brace { "brace" } else { "bracket" };
            let members = g
                .staves
                .iter()
                .map(|id| indices[id].to_string())
                .collect::<Vec<_>>()
                .join(",");
            out.push(format!("!group({kind},{members})"));
        }
        for p in &self.m.parts {
            let lines = p
                .staves
                .iter()
                .map(|staff| self.staff_body(p, staff, indices.len() == 1))
                .collect::<Result<Vec<_>>>()?;
            let mut lines = lines;
            let order = voice_order(p);
            if !order.iter().is_sorted() {
                let order = order
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                lines.insert(0, format!("!voiceOrder({order})"));
            }
            out.push(format!(
                "!part({}{}){{{}}}",
                quote(&p.name),
                instrument(&p.instrument),
                lines.join(" ")
            ));
        }
        Ok(out.join(" "))
    }

    fn staff_body(&self, p: &Part, staff: &Staff, shorthand: bool) -> Result<String> {
        let voices = p
            .voices
            .iter()
            .filter(|v| v.staff == staff.id)
            .collect::<Vec<_>>();
        if voices.is_empty() {
            return Ok(format!(
                "!staff({},{}){{!noVoice}}",
                label(&staff.name),
                header::clef_name(staff.clef)
            ));
        }
        let mut lines = vec![];
        for v in &voices {
            let body = self.lane(v)?;
            if voices.len() == 1 && v.name.is_empty() && v.instrument.is_none() {
                lines.push(body);
            } else {
                lines.push(format!(
                    "!voice({}{}){{{body}}}",
                    label(&v.name),
                    instrument(&v.instrument)
                ));
            }
        }
        let body = lines.join(" ");
        if shorthand && staff.name.is_empty() {
            Ok(body)
        } else {
            Ok(format!(
                "!staff({},{}){{{body}}}",
                label(&staff.name),
                header::clef_name(staff.clef)
            ))
        }
    }
}
