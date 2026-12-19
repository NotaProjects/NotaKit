//! 分页编辑共享的依赖分析和谱行缓存。缓存节点始终以谱行原点为基准。
use crate::scene::Node as Group;
use nota_projection::rhythm::MeasureWidth;
use nota_projection::vertical::{Placement, SystemBlock};
use nota_score::{EventKind, Index, MarkKind, Node, NotaScore};
use std::ops::Range;

#[derive(Default)]
pub struct PagePlan {
    pub enabled: bool,
    previous: Option<NotaScore>,
    frames: Vec<Frame>,
    pub updated: Option<usize>,
    pub widths: Vec<MeasureWidth>,
    pub bars: Range<usize>,
    pub geometry: Range<usize>,
}

pub struct Frame {
    pub first: usize,
    pub position: Placement,
    pub block: SystemBlock,
    pub group: Group,
}

// 对比两次实际排版的快照，覆盖撤销、重做和批量提交。只接纳一个可证明局部的差异。
fn changed_bar(mut previous: NotaScore, next: &NotaScore, index: &Index) -> Option<usize> {
    let old = previous.music_mut().ok()?;
    let music = next.music().ok()?;
    if old.marks != music.marks {
        let (a, b) = old
            .marks
            .iter_mut()
            .zip(&music.marks)
            .find(|(a, b)| **a != **b)?;
        let event = match (&mut a.kind, &b.kind) {
            (MarkKind::Finger { note, text }, MarkKind::Finger { text: new, .. }) => {
                text.clone_from(new);
                index.notes.get(note)?.0
            }
            (MarkKind::Lyric { start, text, .. }, MarkKind::Lyric { text: new, .. }) => {
                // 多段歌词的段号和首字缩进可能影响其他页。
                if music
                    .marks
                    .iter()
                    .any(|m| matches!(m.kind, MarkKind::Lyric { verse, .. } if verse > 1))
                {
                    return None;
                }
                text.clone_from(new);
                *start
            }
            _ => return None,
        };
        return (&previous == next).then_some(index.events.get(&event)?.measure);
    }
    let (bar, (old, new)) = old
        .measures
        .iter_mut()
        .zip(&music.measures)
        .enumerate()
        .find(|(_, (a, b))| **a != **b)?;
    for (voice, nodes) in &mut old.voices {
        let after = new.voices.get(voice)?;
        let Some(i) = nodes.iter().zip(after).position(|(a, b)| a != b) else {
            continue;
        };
        let (Node::Event(a), Node::Event(b)) = (&mut nodes[i], &after[i]) else {
            return None;
        };
        match (&a.kind, &b.kind) {
            (EventKind::Chord(x), EventKind::Chord(y))
                if x.iter().map(|n| n.id).eq(y.iter().map(|n| n.id)) =>
            {
                ()
            }
            (EventKind::Rhythm | EventKind::Rest, EventKind::Rhythm | EventKind::Rest) => (),
            _ => return None,
        }
        let retimed = a.duration != b.duration;
        a.kind.clone_from(&b.kind);
        a.duration = b.duration;
        if retimed {
            // 缩短音符会自动填休止，撤销时方向相反。只吸收紧邻的普通休止。
            let rest_count = |seq: &[Node]| {
                seq[i + 1..]
                    .iter()
                    .take_while(|node| {
                        let Node::Event(e) = node else { return false };
                        e.kind == EventKind::Rest
                            && !e.hidden
                            && e.staff.is_none()
                            && e.before.is_empty()
                            && e.after.is_empty()
                    })
                    .count()
            };
            let old_end = i + 1 + rest_count(nodes);
            let new_end = i + 1 + rest_count(after);
            nodes.splice(i + 1..old_end, after[i + 1..new_end].iter().cloned());
        }
        return (&previous == next).then_some(bar);
    }
    None
}

impl PagePlan {
    pub fn track_pages(&mut self) {
        self.enabled = true;
    }

    /// 在构造音符几何之前确定候选谱行。旧谱只消费一次，重排失败后重试必定覆盖整谱。
    pub fn prepare(
        &mut self,
        score: &NotaScore,
        index: &Index,
    ) -> nota_score::Result<Range<usize>> {
        let music = score.music()?;
        let lyrics = music
            .marks
            .iter()
            .any(|m| matches!(m.kind, MarkKind::Lyric { .. }));
        let local = self
            .previous
            .take()
            .and_then(|old| changed_bar(old, score, index))
            .and_then(|bar| self.local_lines(score, index, bar));
        self.updated = local.as_ref().map(|(page, _)| *page);
        self.bars = local.map_or(0..music.measures.len(), |(_, bars)| bars);
        // 歌词的段号和相邻音节由全声部决定，保留完整声部输入，仍只重绘关联行。
        self.geometry = if lyrics {
            0..music.measures.len()
        } else {
            self.bars.clone()
        };
        Ok(self.geometry.clone())
    }

    pub fn same_lines(&self, starts: impl Iterator<Item = usize>) -> bool {
        self.frames.iter().map(|f| f.first).eq(starts)
    }

    pub fn reusable(&self, i: usize) -> Option<&Frame> {
        let page = self.updated?;
        let frame = self.frames.get(i)?;
        (frame.position.page != page || !self.bars.contains(&frame.first)).then_some(frame)
    }

    pub fn cached_group(&self, frame: &Frame) -> Group {
        if Some(frame.position.page) == self.updated {
            frame.group.clone()
        } else {
            Group::group()
        }
    }

    // 先校验全部页，再替换脏行。其余页面只读取轮廓，不复制场景树。
    pub fn store(
        &mut self,
        score: &NotaScore,
        layout: &[Placement],
        mut build: impl FnMut(usize) -> (usize, SystemBlock, Group),
    ) -> Option<()> {
        if !self.enabled {
            return Some(());
        }
        if let Some(page) = self.updated {
            if layout.len() != self.frames.len()
                || layout
                    .iter()
                    .zip(&self.frames)
                    .any(|(p, f)| !p.compatible(f.position, page))
            {
                return None;
            }
        } else {
            self.frames.clear();
            if layout.last().is_none_or(|p| p.page == 0) {
                return Some(());
            }
        }
        for (i, &position) in layout.iter().enumerate() {
            if self.reusable(i).is_some() {
                self.frames[i].position = position;
                continue;
            }
            let (first, block, group) = build(i);
            let frame = Frame {
                first,
                position,
                block,
                group,
            };
            if self.updated.is_some() {
                self.frames[i] = frame;
            } else {
                self.frames.push(frame);
            }
        }
        self.previous = Some(score.clone());
        Some(())
    }

    fn local_lines(
        &self,
        score: &NotaScore,
        index: &Index,
        bar: usize,
    ) -> Option<(usize, Range<usize>)> {
        let frames = &self.frames;
        if frames.first()?.first != 0 {
            return None;
        }
        let line_of = |bar: usize| frames.partition_point(|f| f.first <= bar) - 1;
        let line = line_of(bar);
        let page = frames[line].position.page;
        let mut spans = Vec::new();
        let music = score.music().ok()?;
        // 线段的弧度、斜率等取决于另一端，只有关联行跨页时才回到整谱。
        let event_bar = |id| index.events.get(&id).map(|loc| loc.measure);
        for mark in &music.marks {
            let (start, end) = match mark.kind {
                MarkKind::Range { start, end, .. }
                | MarkKind::Lyric {
                    start,
                    end: Some(end),
                    ..
                } => (event_bar(start)?, event_bar(end)?),
                MarkKind::Tie { from, to } => (
                    event_bar(index.notes.get(&from)?.0)?,
                    event_bar(index.notes.get(&to)?.0)?,
                ),
                MarkKind::Ending { start, end, .. } => (
                    music.boundaries.iter().position(|b| b.id == start)?,
                    music
                        .boundaries
                        .iter()
                        .position(|b| b.id == end)?
                        .checked_sub(1)?,
                ),
                _ => continue,
            };
            let a = line_of(start.min(end));
            let b = line_of(start.max(end));
            if a == b {
                continue;
            }
            spans.push((a, b));
        }
        // 共用一行的线段也可能相互避让。按行合并相交区间，覆盖间接相连的所有谱行。
        spans.push((line, line));
        spans.sort_unstable();
        let mut spans = spans.into_iter();
        let (mut first, mut last) = spans.next()?;
        for (a, b) in spans {
            if a <= last {
                last = last.max(b);
            } else if last < line {
                (first, last) = (a, b);
            } else {
                break;
            }
        }
        if frames[first].position.page != frames[last].position.page {
            return None;
        }
        let end = frames
            .get(last + 1)
            .map_or(music.measures.len(), |f| f.first);
        Some((page, frames[first].first..end))
    }
}
