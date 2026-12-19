use crate::*;
use std::collections::BTreeSet;
mod projection;
mod relations;
pub use projection::valid_tempo;

/// 将校验过的原谱和本次校验生成的事件索引绑定，写回时不会传入另一份谱的索引。
pub struct ValidatedScore<'a> {
    score: &'a NotaScore,
    index: Index<'a>,
}

impl<'a> ValidatedScore<'a> {
    pub fn new(score: &'a NotaScore) -> Result<Self> {
        let (_, index) = score.validated_parts()?;
        Ok(Self { score, index })
    }

    pub fn score(&self) -> &'a NotaScore {
        self.score
    }

    pub fn index(&self) -> &Index<'a> {
        &self.index
    }

    pub fn into_parts(self) -> (&'a NotaScore, Index<'a>) {
        (self.score, self.index)
    }
}

/// 已提交的原谱和计时不能分开替换。历史记录只保存原谱，避免每次编辑多保留一整份计时表。
pub struct CheckedDocument {
    score: NotaScore,
    timing: Option<Timing>,
}

impl CheckedDocument {
    pub fn new(score: NotaScore) -> Result<Self> {
        Self::check(score, |_| Ok(()))
    }

    pub fn check(
        score: NotaScore,
        check: impl FnOnce(ValidatedScore<'_>) -> Result<()>,
    ) -> Result<Self> {
        let (timing, index) = score.validated_parts()?;
        check(ValidatedScore {
            score: &score,
            index,
        })?;
        Ok(Self {
            score,
            timing: Some(timing),
        })
    }

    pub fn score(&self) -> &NotaScore {
        &self.score
    }

    pub fn display(&mut self, view: View) {
        self.score.view = view;
    }

    pub fn discard_timing(&mut self) {
        self.timing = None;
    }

    /// 快照和排版共用提交时的计时表。撤销或重做恢复的历史记录按需重新计拍。
    pub fn timing(&self) -> Result<std::borrow::Cow<'_, Timing>> {
        use std::borrow::Cow;
        match &self.timing {
            Some(t) => Ok(Cow::Borrowed(t)),
            None => timing(&self.score).map(Cow::Owned),
        }
    }

    /// 索引中有对事件的借用，在最终存储位置重新绑定。对象编号已在提交时校验。
    pub fn layout_parts(&self) -> Result<(std::borrow::Cow<'_, Timing>, Index<'_>)> {
        Ok((self.timing()?, Index::for_document(&self.score)))
    }
}

impl NotaScore {
    /// 结构矛盾阻止编辑，缺拍、重复来源不足等只由 timing 给出提示。
    pub fn validate(&self) -> Result<()> {
        self.validated_timing().map(|_| ())
    }

    /// 从外部读入的整谱在校验时已计拍，排版可直接复用。
    pub fn validated_timing(&self) -> Result<Timing> {
        self.validated_parts().map(|(time, _)| time)
    }

    /// 在同一次只读操作中复用校验产生的拍位和事件索引。独立符号没有音乐事件。
    pub fn validated_parts(&self) -> Result<(Timing, Index<'_>)> {
        self.print.width_pt()?;
        self.print.line_gap_mm()?;
        self.print.page_mm()?;
        for (role, font) in &self.print.fonts {
            font.validate(role)?;
        }
        let mut hide = BTreeSet::new();
        for name in &self.print.hide {
            if !matches!(
                name.as_str(),
                "clef" | "time" | "key" | "barlines" | "header"
            ) || !hide.insert(name)
            {
                return Err("隐藏项无效或重复".into());
            }
        }
        let index = match &self.body {
            Body::Symbols(symbols) => {
                let mut ids = BTreeSet::new();
                if symbols.is_empty()
                    || symbols.iter().any(|s| {
                        s.args.len() != 1
                            || s.args[0].is_empty()
                            || s.id.0 == 0
                            || s.id.0 >= u32::MAX / 2
                            || !ids.insert(s.id)
                    })
                {
                    return Err("独立符号序列为空或无效".into());
                }
                Index::default()
            }
            Body::Music(m) => {
                structure(m)?;
                let index = m.index()?;
                relations::check(m, &index)?;
                projection::check(m)?;
                index
            }
        };
        Ok((timing(self)?, index))
    }
}

pub fn millimeters(text: &str) -> Result<f64> {
    text.strip_suffix("mm")
        .and_then(|s| s.parse().ok())
        .filter(|v| *v > 0.0 && *v <= 2000.0)
        .ok_or_else(|| format!("无效的毫米尺寸 {text}"))
}

fn structure(m: &Music) -> Result<()> {
    fifths(&m.key)?;
    m.meter.capacity()?;
    let mut staves = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut voices = BTreeSet::new();
    for p in &m.parts {
        for id in p
            .instrument
            .iter()
            .chain(p.voices.iter().filter_map(|v| v.instrument.as_ref()))
        {
            if !valid_instrument(id) {
                return Err("乐器标识无效".into());
            }
        }
        if p.staves.is_empty() {
            return Err("分部缺少谱表".into());
        }
        for staff in &p.staves {
            if !staff.name.is_empty() && !names.insert(&staff.name) {
                return Err("谱表重名".into());
            }
            staves.insert(staff.id);
        }
        for voice in &p.voices {
            if !p.staves.iter().any(|s| s.id == voice.staff) {
                return Err("声部默认谱表不属于本分部".into());
            }
            voices.insert(voice.id);
        }
    }
    if voices.is_empty() || staves.is_empty() {
        return Err("乐谱至少保留一个声部和一条谱表".into());
    }
    for g in &m.staff_groups {
        let set: BTreeSet<_> = g.staves.iter().copied().collect();
        if set.len() < 2 || set.len() != g.staves.len() || !set.is_subset(&staves) {
            return Err("谱表分组引用无效".into());
        }
    }
    let n = m.measures.len();
    if m.boundaries.len() != if n == 0 { 0 } else { n + 1 } {
        return Err("小节数与共享边界数不符".into());
    }
    for (i, b) in m.boundaries.iter().enumerate() {
        if (i == 0 || i == n) && b.flow != Flow::Auto {
            return Err("不能在曲首或曲末断行或换页".into());
        }
        if matches!(
            b.line,
            Barline::Repeat {
                start: false,
                end: None
            }
        ) {
            return Err("反复线缺少方向".into());
        }
    }
    for (i, b) in m.measures.iter().enumerate() {
        if i == 0 && (b.key.is_some() || b.meter.is_some()) {
            return Err("首小节的调拍应写在谱首".into());
        }
        if let Some(key) = &b.key {
            fifths(key)?;
        } else if b.cancel {
            return Err("只有转调可要求取消原调号".into());
        }
        if let Some(meter) = &b.meter {
            meter.capacity()?;
        }
        if b.voices.is_empty() {
            return Err(format!("第 {} 小节没有参与声部", i + 1));
        }
        for (&voice, nodes) in &b.voices {
            if !voices.contains(&voice) {
                return Err("小节引用了未知声部".into());
            }
            sequence(nodes, &staves, 0)
                .map_err(|err| format!("第 {} 小节，声部 {}，{err}", i + 1, voice.0))?;
        }
    }
    let mut members = BTreeSet::new();
    for g in &m.groups {
        let at = |id| {
            m.measures
                .iter()
                .position(|v| v.id == id)
                .ok_or("跨小节组缺少端点")
        };
        let (start, end) = (at(g.start)?, at(g.end)?);
        if start >= end {
            return Err("跨小节组至少需要两个小节".into());
        }
        for b in &m.measures[start..=end] {
            let Some([Node::Event(e)]) = b.voices.get(&g.voice).map(Vec::as_slice) else {
                return Err("跨小节组成员缺失".into());
            };
            if !members.insert((b.id, g.voice))
                || !matches!(
                    (g.kind, &e.kind),
                    (BarGroupKind::MultiRest, EventKind::BarRest)
                        | (BarGroupKind::RepeatBars, EventKind::RepeatBar)
                )
            {
                return Err("跨小节组成员种类不符或重叠".into());
            }
        }
    }
    Ok(())
}

fn sequence(nodes: &[Node], staves: &BTreeSet<StaffId>, depth: usize) -> Result<()> {
    if depth > 32 {
        return Err("连音嵌套过深".into());
    }
    for node in nodes {
        match node {
            Node::Event(e) => {
                match e.kind {
                    EventKind::BarRest | EventKind::BlankBar | EventKind::RepeatBar
                        if depth > 0 || nodes.len() != 1 =>
                    {
                        return Err("整小节对象必须独占声部小节".into())
                    }
                    EventKind::RepeatBeat if depth > 0 => return Err("拍重复不能放入连音组".into()),
                    _ => {}
                }
                event(e, staves, false)?;
            }
            Node::Tuplet(t) => {
                if t.actual == 0 || t.normal == 0 || t.children.is_empty() {
                    return Err("连音比例和成员数必须为正".into());
                }
                Duration {
                    unit: t.unit,
                    dots: 0,
                }
                .value()?;
                sequence(&t.children, staves, depth + 1)?;
            }
            Node::Tremolo(t) => {
                if !(1..=4).contains(&t.strokes) || t.events[0].duration != t.events[1].duration {
                    return Err("双音震音两端须等长并标 1 到 4 条斜线".into());
                }
                for e in &t.events {
                    if e.notes().is_empty() {
                        return Err("双音震音须有音高".into());
                    }
                    event(e, staves, false)?;
                }
            }
        }
    }
    Ok(())
}

fn event(e: &Event, staves: &BTreeSet<StaffId>, grace: bool) -> Result<()> {
    use EventKind::*;
    if e.staff.is_some_and(|s| !staves.contains(&s)) {
        return Err("显示谱表不存在".into());
    }
    if e.hidden && !matches!(e.kind, Rest | BarRest) {
        return Err("只能隐藏休止".into());
    }
    if matches!(e.kind, Chord(_) | Rest | Rhythm | Blank | Skip) != e.duration.is_some() {
        return Err("事件种类与书写时值冲突".into());
    }
    if let Some(d) = e.duration {
        d.value()?;
    }
    if (grace || matches!(e.kind, Chord(_))) && e.notes().is_empty() {
        return Err("音组至少需要一个单音".into());
    }
    if (!e.before.is_empty() || !e.after.is_empty()) && (grace || e.notes().is_empty()) {
        return Err("倚音必须依附有音高的主音".into());
    }
    for note in e.notes() {
        let p = note.pitch;
        if !matches!(p.step, 'A'..='G')
            || !(-2..=2).contains(&p.alter)
            || !(0..=9).contains(&p.octave)
        {
            return Err("音高拼写无效".into());
        }
    }
    for child in e.before.iter().chain(&e.after) {
        event(child, staves, true)?;
    }
    Ok(())
}
