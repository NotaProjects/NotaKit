use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopySelection {
    pub events: Vec<EventId>,
    pub measure: Option<MeasureId>,
    pub measures_only: bool,
    pub lane: bool,
}
#[derive(Serialize, Debug)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MusicClip {
    Measures {
        measures: Vec<Measure>,
        marks: Vec<Mark>,
    },
    Events {
        nodes: Vec<Node>,
        voice: VoiceId,
        marks: Vec<Mark>,
    },
}

impl CopySelection {
    fn bars(&self, m: &Music, idx: &Index) -> Result<Option<(usize, usize)>> {
        if self.measures_only || self.events.is_empty() {
            let Some(measure) = self.measure else {
                return Ok(None);
            };
            let i = measure_index(m, measure)?;
            return Ok(
                (self.measures_only || m.measures[i].voices.values().all(Vec::is_empty))
                    .then_some((i, i)),
            );
        }
        if self.lane || self.events.len() < 2 {
            return Ok(None);
        }
        // 客户端可按声部收集，索引按小节收集。验证集合完整性，不依赖传入顺序。
        let mut ids = BTreeSet::new();
        let (mut first, mut last) = (usize::MAX, 0);
        for &id in &self.events {
            let bar = idx.event(id)?.measure;
            first = first.min(bar);
            last = last.max(bar);
            if !ids.insert(id) {
                return Err("选区包含重复事件".into());
            }
        }
        Ok(idx
            .events
            .iter()
            .all(|(id, loc)| !(first..=last).contains(&loc.measure) || ids.contains(id))
            .then_some((first, last)))
    }
    pub fn whole_bars(&self, m: &Music) -> Result<Option<(usize, usize)>> {
        if !self.measures_only && !self.events.is_empty() && (self.lane || self.events.len() == 1) {
            return Ok(None);
        }
        self.bars(m, &m.index()?)
    }
    pub fn export(&self, m: &Music) -> Result<MusicClip> {
        let idx = m.index()?;
        if let Some((a, b)) = self.bars(m, &idx)? {
            let bars = &m.measures[a..=b];
            if bars
                .iter()
                .any(|bar| bar.key.is_some() || bar.meter.is_some() || bar.pickup)
            {
                return Err("请避开转调、变拍或弱起小节".into());
            }
            let in_group = m.groups.iter().any(|g| {
                measure_index(m, g.start).is_ok_and(|i| i <= b)
                    && measure_index(m, g.end).is_ok_and(|i| i >= a)
            });
            let ending = m.marks.iter().any(|k| {
                matches!(k.kind, MarkKind::Ending { start, end, .. }
                    if m.boundaries[..=b].iter().any(|x| x.id == start) &&
                        m.boundaries[a+1..].iter().any(|x| x.id == end))
            });
            if in_group
                || ending
                || m.boundaries[a..=b + 1]
                    .iter()
                    .any(|x| matches!(x.line, Barline::Repeat { .. }))
                || idx
                    .events
                    .values()
                    .any(|e| (a..=b).contains(&e.measure) && e.event.kind == EventKind::RepeatBar)
            {
                return Err("请先处理选区内的反复段、房号或多小节组合".into());
            }
            let ids = bars.iter().map(|bar| bar.id).collect();
            let events = idx
                .events
                .iter()
                .filter_map(|(id, e)| (a..=b).contains(&e.measure).then_some(*id));
            let marks = clip_marks(m, &idx, events, &ids)?;
            return Ok(MusicClip::Measures {
                measures: bars.to_vec(),
                marks,
            });
        }
        let first = idx.event(*self.events.first().ok_or("请先选音")?)?;
        let voice = first.voice;
        let seq = &m.measures[first.measure].voices[&voice];
        let ids: BTreeSet<_> = self.events.iter().copied().collect();
        if self.events.iter().enumerate().any(|(i, id)| {
            idx.sequence.get(first.order + i) != Some(id)
                || idx.events[id].voice != voice
                || idx.events[id].measure != first.measure
        }) {
            return Err("请选择同一小节、同一声部的连续音符，或选中完整小节".into());
        }
        let nodes: Vec<_> = seq
            .iter()
            .filter(|n| {
                matches!(n, Node::Event(e)
                if ids.contains(&e.id) && e.before.is_empty() && e.after.is_empty())
            })
            .cloned()
            .collect();
        if nodes.len() != self.events.len() {
            return Err("含倚音、连音组或震音时请复制完整小节".into());
        }
        if nodes
            .iter()
            .any(|n| matches!(n,Node::Event(e) if e.kind==EventKind::RepeatBar))
        {
            return Err("请先展开选区的小节重复再复制".into());
        }
        let marks = clip_marks(m, &idx, ids.into_iter(), &BTreeSet::new())?;
        Ok(MusicClip::Events {
            nodes,
            voice,
            marks,
        })
    }
}

fn clip_marks(
    m: &Music,
    idx: &Index,
    events: impl Iterator<Item = EventId>,
    bars: &BTreeSet<MeasureId>,
) -> Result<Vec<Mark>> {
    let mut map = Remap::default();
    for id in events {
        map.events.insert(id, id);
        for note in idx.events[&id].event.notes() {
            map.notes.insert(note.id, note.id);
        }
    }
    Ok(map
        .selected_marks(m, Some(bars))?
        .into_iter()
        .cloned()
        .collect())
}
impl Remap {
    // 谱内复制和剪贴板导出都必须保留关系的两个端点。剪贴板另有限制，不能携带全局结构。
    pub(super) fn selected_marks<'a>(
        &self,
        m: &'a Music,
        bars: Option<&BTreeSet<MeasureId>>,
    ) -> Result<Vec<&'a Mark>> {
        let mut marks = vec![];
        for k in &m.marks {
            match &k.kind {
                MarkKind::Tie { from, to }
                    if self.notes.contains_key(from) != self.notes.contains_key(to) =>
                {
                    return Err("请完整选中延音线两端".into())
                }
                MarkKind::Lyric {
                    start,
                    end: Some(end),
                    ..
                }
                | MarkKind::Range { start, end, .. }
                    if self.events.contains_key(start) != self.events.contains_key(end) =>
                {
                    return Err("请完整选中跨界连线或一字多音".into())
                }
                MarkKind::Point { anchor, name, .. }
                | MarkKind::Navigation { anchor, name, .. }
                    if bars.is_some() =>
                {
                    let restricted = match anchor {
                        Anchor::Before(id) | Anchor::After(id) => {
                            self.events.contains_key(id)
                                && (name == "toClef"
                                    || matches!(k.kind, MarkKind::Navigation { .. }))
                        }
                        Anchor::Fixed(id, _) | Anchor::Start(id) | Anchor::End(id) => {
                            bars.is_some_and(|ids| ids.contains(id))
                        }
                    };
                    if restricted {
                        return Err("选区包含跳转、谱号变化或固定拍位记号，请调整范围".into());
                    }
                }
                _ => {}
            }
            if self.mark(&k.kind).is_some() {
                marks.push(k)
            }
        }
        Ok(marks)
    }
    pub(super) fn copied_marks(&self, m: &Music) -> Result<Vec<MarkKind>> {
        Ok(self
            .selected_marks(m, None)?
            .into_iter()
            .filter_map(|k| self.mark(&k.kind))
            .collect())
    }
}
