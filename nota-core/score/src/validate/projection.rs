use crate::*;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

impl Music {
    /// 同一分部的谱表可跨过内层组，谱面和文本都按最外层组指定的顺序排列。
    pub fn ordered_staves(&self) -> Result<Vec<&Staff>> {
        let mut staves: Vec<_> = self.staves().collect();
        if self.staff_groups.is_empty() {
            return Ok(staves);
        }
        let mut groups: Vec<_> = self.staff_groups.iter().collect();
        groups.sort_by_key(|g| Reverse(g.staves.len()));
        let mut assigned = BTreeSet::new();
        for group in &groups {
            if group.staves.iter().any(|s| assigned.contains(s)) {
                continue;
            }
            let rank: BTreeMap<_, _> = group
                .staves
                .iter()
                .enumerate()
                .map(|(i, &s)| (s, i))
                .collect();
            if rank.len() < 2 || rank.len() != group.staves.len() {
                return Err("谱表分组成员无效".into());
            }
            let first = staves
                .iter()
                .position(|s| rank.contains_key(&s.id))
                .ok_or("谱表分组无起点")?;
            let section = staves
                .get_mut(first..first + rank.len())
                .filter(|slice| slice.iter().all(|s| rank.contains_key(&s.id)))
                .ok_or("独立谱表分组必须连续")?;
            section.sort_by_key(|s| rank[&s.id]);
            assigned.extend(group.staves.iter().copied());
        }

        let positions: BTreeMap<_, _> = staves.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
        let mut spans = vec![];
        for group in groups {
            let start = *group
                .staves
                .first()
                .and_then(|id| positions.get(id))
                .ok_or("谱表分组无起点")?;
            let end = start + group.staves.len();
            if !staves
                .get(start..end)
                .is_some_and(|slice| slice.iter().map(|s| s.id).eq(group.staves.iter().copied()))
            {
                return Err("内层谱表分组必须与外层连续同序".into());
            }
            spans.push((start, Reverse(end)));
        }
        spans.sort_unstable();
        let mut stack = vec![];
        for (start, Reverse(end)) in spans {
            while stack.last().is_some_and(|&right| start >= right) {
                stack.pop();
            }
            if stack.last().is_some_and(|&right| end > right) {
                return Err("谱表分组不能交叉".into());
            }
            stack.push(end);
        }
        Ok(staves)
    }
}

pub(super) fn check(m: &Music) -> Result<()> {
    m.ordered_staves()?;
    for mark in &m.marks {
        let MarkKind::Point {
            scope,
            anchor,
            name,
            ..
        } = &mark.kind
        else {
            continue;
        };
        use Anchor::*;
        let independent = matches!(anchor, Before(_) | Fixed(..) | Start(_));
        let legal = match name.as_str() {
            "toClef" => independent && matches!(scope, Scope::Staff(_)),
            "pedal" | "pedalUp" => matches!(scope, Scope::Staff(_)),
            "tempo" => independent,
            "largo" | "adagio" | "andante" | "moderato" | "allegro" | "presto" | "rit" | "rall"
            | "accel" | "aTempo" | "tempoI" | "text" | "figures" | "chord" | "function"
            | "roman" | "pppp" | "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" | "ffff"
            | "sf" | "sfz" | "sffz" | "fp" | "fz" | "rfz" => independent,
            // relations 已检查这些记号与前一事件、小节末尾的绑定。
            "space" | "breath" | "caesura" => true,
            _ => matches!(anchor, Before(_)),
        };
        if !legal {
            return Err(format!("记号 {name} 的作用范围、落点或参数无效"));
        }
    }
    Ok(())
}

pub fn valid_tempo(args: &[String]) -> bool {
    let Some((speed, args)) = args.split_first() else {
        return false;
    };
    if !speed.parse::<u16>().is_ok_and(|v| v > 0) {
        return false;
    }
    let [arg] = args else { return args.is_empty() };
    let Some(s) = arg.strip_prefix("unit=") else {
        return false;
    };
    let base = s.trim_end_matches('.');
    let Ok(unit) = base.parse() else { return false };
    let Ok(dots) = (s.len() - base.len()).try_into() else {
        return false;
    };
    Duration { unit, dots }.value().is_ok()
}
