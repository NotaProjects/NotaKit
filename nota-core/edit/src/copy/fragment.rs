use super::{measure_index, Remap, Transaction};
use crate::{events::groups::edge, locate::Slot, Position, Selection};
use nota_score::*;
use std::collections::BTreeSet;

// 复制同一声部的连续片段。整小节另起新小节，截取两端时在选区末尾拼接，
// 原尾部移至副本之后。涉及全谱的结构变化须显式处理，不能随音符重复。
impl Transaction {
    pub(super) fn copy_fragment(
        &mut self,
        start: EventId,
        end: EventId,
        first: Slot,
        last: Slot,
        at: Position,
    ) -> Result<()> {
        let music = self.state.score.music()?;
        let (a, b, voice) = (first.measure, last.measure, first.voice);
        let end_id = music.measures[b].id;
        if a >= b || last.voice != voice {
            return Err("请按顺序选择同一声部的连续片段".into());
        }
        if at.group.is_some()
            || at.before.is_some()
            || at.after.is_some_and(|id| id != end)
            || at.voice.is_some_and(|v| v != voice)
            || at.measure.is_some_and(|m| m != end_id)
        {
            return Err("跨小节片段只能复制到原选区之后".into());
        }
        let left = first.parents.first().copied().unwrap_or(first.index);
        let right = last.parents.first().copied().unwrap_or(last.index);
        let tail = &music.measures[b].voices[&voice];
        if edge(&music.measures[a].voices[&voice][left], false) != Some(start)
            || edge(&tail[right], true) != Some(end)
        {
            return Err("跨小节复制请完整选中计时组和主音".into());
        }
        let whole = left == 0 && right + 1 == tail.len();
        let multi_rests = check_boundaries(music, voice, a, b)?;
        let end_line = music.boundaries[b + 1].line;
        let mut map = Remap::default();
        let mut bars = Vec::new();
        for i in a..=b {
            let src = music.measures[i]
                .voices
                .get(&voice)
                .ok_or("选区内有缺席小节，请分段复制")?;
            let from = if i == a { left } else { 0 };
            let until = if i == b { right + 1 } else { src.len() };
            let mut nodes = src[from..until].to_vec();
            if nodes
                .iter()
                .any(|n| matches!(n,Node::Event(e) if e.kind == EventKind::RepeatBar))
            {
                return Err("请先展开选区的小节重复再复制".into());
            }
            map.assign(&mut nodes, &mut self.ids);
            bars.push(nodes);
        }
        let events = music
            .index()?
            .sequence
            .iter()
            .filter_map(|id| map.events.get(id).copied())
            .collect();
        let marks: Vec<_> = music
            .marks
            .iter()
            .filter_map(|m| map.mark(&m.kind))
            .collect();
        let before = music.measures.get(b + 1).map(|m| m.id);
        let target = b + usize::from(whole);
        let added = b - a + usize::from(whole);
        for _ in 0..added {
            self.insert_measure(before, Some(voice), true, false)?;
        }
        let music = self.state.score.music_mut()?;
        if !whole {
            let origin = music.measures[b].voices.get_mut(&voice).unwrap();
            let suffix = origin.split_off(right + 1);
            origin.append(&mut bars[0]);
            bars[0] = std::mem::take(origin);
            bars.last_mut().unwrap().extend(suffix);
        }
        for (offset, seq) in bars.into_iter().enumerate() {
            music.measures[target + offset].voices.insert(voice, seq);
            if offset > 0 {
                music.boundaries[target + offset].line = music.boundaries[a + offset].line;
            }
        }
        music.boundaries[b + added + 1].line = end_line;
        music.marks.extend(marks.into_iter().map(|kind| Mark {
            id: self.ids.alloc(),
            kind,
        }));
        for (from, to) in multi_rests {
            music.groups.push(BarGroup {
                id: self.ids.alloc(),
                kind: BarGroupKind::MultiRest,
                voice,
                start: music.measures[target + from].id,
                end: music.measures[target + to].id,
            });
        }
        self.state.selection = Selection {
            events,
            measure: Some(music.measures[target].id),
            voice: Some(voice),
            ..Default::default()
        };
        Ok(())
    }
}

fn check_boundaries(
    music: &Music,
    voice: VoiceId,
    a: usize,
    b: usize,
) -> Result<Vec<(usize, usize)>> {
    let mut multi_rests = vec![];
    for group in music.groups.iter().filter(|g| g.voice == voice) {
        let left = measure_index(music, group.start)?;
        let right = measure_index(music, group.end)?;
        if left > b || right < a {
            continue;
        }
        if left < a || right > b {
            return Err("请完整选择多小节分组".into());
        }
        if group.kind == BarGroupKind::MultiRest {
            multi_rests.push((left - a, right - a));
        }
    }
    if music.measures[a + 1..=b]
        .iter()
        .any(|m| m.meter.is_some() || m.key.is_some() || m.pickup)
    {
        return Err("选区内有变拍、转调或弱起，请分段复制".into());
    }
    let boundaries = &music.boundaries[a + 1..=b + 1];
    let end = &music.boundaries[b + 1];
    if boundaries
        .iter()
        .any(|l| l.flow != Flow::Auto || matches!(l.line, Barline::Repeat { .. }))
        || music.boundaries[a + 1..=b]
            .iter()
            .any(|l| l.line == Barline::Final)
        || !matches!(
            end.line,
            Barline::Omitted | Barline::Single | Barline::Final
        )
    {
        return Err("选区内有反复、换行或特殊结束边界，请分段复制".into());
    }
    let touched: BTreeSet<_> = boundaries.iter().map(|l| l.id).collect();
    let measures: BTreeSet<_> = music.measures[a..=b].iter().map(|m| m.id).collect();
    for m in &music.marks {
        match &m.kind {
            MarkKind::Ending { start, end, .. }
                if touched.contains(start) || touched.contains(end) =>
            {
                return Err("选区跨越房号边界，请分段复制".into())
            }
            MarkKind::Navigation {
                anchor: Anchor::Start(id) | Anchor::Fixed(id, _) | Anchor::End(id),
                ..
            } if measures.contains(id) => return Err("选区内有跳转记号，请分段复制".into()),
            _ => {}
        }
    }
    Ok(multi_rests)
}
