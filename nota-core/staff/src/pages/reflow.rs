//! 缓存最近一次原谱和谱行尺寸。只有单音变化且分行、跨页依赖允许时才复用。
use crate::model::StaffLayout;
use nota_score::{EventKind, Index, MarkKind, Node, NotaScore};

#[derive(Default)]
pub struct PagePlan {
    pub(super) enabled: bool,
    previous: Option<NotaScore>,
    pub(super) frames: Vec<Frame>,
    pub updated: Option<usize>,
}

pub(super) struct Frame {
    pub first: usize,
    pub page: usize,
    pub top: f64,
    pub height: f64,
}

// 对照完整原谱，只有替换一个音高后完全相等才可复用。改音也可能让编辑器删除延音线。
fn pitch_change(mut previous: NotaScore, next: &NotaScore) -> Option<usize> {
    let bars = &mut previous.music_mut().ok()?.measures;
    let (bar, (old, new)) =
        bars.iter_mut().zip(&next.music().ok()?.measures).enumerate().find(|(_, (a, b))| **a != **b)?;
    for (voice, nodes) in &mut old.voices {
        for (a, b) in nodes.iter_mut().zip(new.voices.get(voice)?) {
            if a == b {
                continue;
            }
            let (Node::Event(a), Node::Event(b)) = (a, b) else { return None };
            let (EventKind::Chord(a), EventKind::Chord(b)) = (&mut a.kind, &b.kind) else { return None };
            let (a, b) = a.iter_mut().zip(b).find(|(a, b)| a.pitch != b.pitch)?;
            a.pitch = b.pitch;
            return (&previous == next).then_some(bar);
        }
    }
    None
}

impl PagePlan {
    pub fn track_pages(&mut self) {
        self.enabled = true;
    }

    pub(super) fn prepare(&mut self, score: &StaffLayout, index: &Index) {
        self.updated = self
            .previous
            .take()
            .and_then(|old| pitch_change(old, score.score))
            .and_then(|bar| self.local_page(score, index, bar));
    }

    pub(super) fn save(&mut self, score: &StaffLayout) {
        if !self.enabled {
            return;
        }
        self.previous = self.frames.last().filter(|f| f.page > 0).map(|_| score.score.clone());
    }

    fn local_page(&self, score: &StaffLayout, index: &Index, bar: usize) -> Option<usize> {
        let frames = &self.frames;
        if frames.first()?.first != 0
            || frames.len() != score.systems.len()
            || frames.iter().zip(&score.systems).any(|(f, s)| f.first != score.measures[s.first_measure].ordinal)
        {
            return None;
        }
        let page_of = |bar: usize| frames[frames.partition_point(|f| f.first <= bar) - 1].page;
        let page = page_of(bar);
        let music = score.score.music().ok()?;
        // 线段的弧度、斜率等取决于另一端，跨过本页的段落也保守地回到整谱。
        let event_bar = |id| index.events.get(&id).map(|loc| loc.measure);
        for mark in &music.marks {
            let (start, end) = match mark.kind {
                MarkKind::Range { start, end, .. } | MarkKind::Lyric { start, end: Some(end), .. } => {
                    (event_bar(start)?, event_bar(end)?)
                }
                MarkKind::Tie { from, to } => {
                    (event_bar(index.notes.get(&from)?.0)?, event_bar(index.notes.get(&to)?.0)?)
                }
                MarkKind::Ending { start, end, .. } => (
                    music.boundaries.iter().position(|b| b.id == start)?,
                    music.boundaries.iter().position(|b| b.id == end)?.checked_sub(1)?,
                ),
                _ => continue,
            };
            let (a, b) = (page_of(start), page_of(end));
            if a != b && (a.min(b)..=a.max(b)).contains(&page) {
                return None;
            }
        }
        Some(page)
    }
}
