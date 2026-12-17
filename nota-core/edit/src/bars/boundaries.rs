use crate::session::Transaction;
use nota_score::*;

pub(crate) fn split(music: &mut Music, ids: &mut Ids, i: usize) {
    if music.measures.is_empty() {
        music
            .boundaries
            .extend([Boundary::new(ids.alloc()), Boundary::new(ids.alloc())]);
        return;
    }
    // 左半沿用原编号。右侧房号起点跟到新边界，左侧终点不动。
    let left = &mut music.boundaries[i];
    let mut right = Boundary::new(ids.alloc());
    if let Barline::Repeat { start: true, end } = left.line {
        right.line = Barline::Repeat {
            start: true,
            end: None,
        };
        left.line = if end.is_some() {
            Barline::Repeat { start: false, end }
        } else {
            Barline::Omitted
        };
    } else if i == music.measures.len() && left.line == Barline::Final {
        std::mem::swap(&mut left.line, &mut right.line);
    }
    for mark in &mut music.marks {
        if let MarkKind::Ending { start, .. } = &mut mark.kind {
            if *start == left.id {
                *start = right.id;
            }
        }
    }
    music.boundaries.insert(i + 1, right);
}

fn merge(left: Barline, right: Barline, first: bool, last: bool) -> Barline {
    use Barline::*;
    let starts = |line| matches!(line, Repeat { start: true, .. });
    let count = |line| {
        if let Repeat { end, .. } = line {
            end
        } else {
            None
        }
    };
    // 只覆盖被删小节的那一对起止方向一起消失。跨小节的反复则收缩。
    let single = starts(left) && count(right).is_some();
    let start = !last && (starts(right) || (!single && starts(left)));
    let end = if first {
        None
    } else {
        count(left).or_else(|| count(right).filter(|_| !single))
    };
    if start || end.is_some() {
        return Repeat { start, end };
    }
    if last && [left, right].contains(&Final) {
        return Final;
    }
    [left, right]
        .into_iter()
        .find(|b| !matches!(b, Repeat { .. } | Omitted) && !(*b == Final && !last))
        .unwrap_or_default()
}

impl Transaction {
    pub(crate) fn join_boundary(&mut self, i: usize) -> Result<()> {
        let music = self.state.score.music_mut()?;
        if music.measures.is_empty() {
            music.boundaries.clear();
            music
                .marks
                .retain(|m| !matches!(m.kind, MarkKind::Ending { .. }));
            return Ok(());
        }
        let right = music.boundaries.remove(i + 1);
        let left = &mut music.boundaries[i];
        let first = i == 0;
        let last = i == music.measures.len();
        let line = merge(left.line, right.line, first, last);
        for l in [left.line, right.line] {
            if !matches!(
                l,
                Barline::Repeat { .. } | Barline::Omitted | Barline::Single
            ) && l != line
            {
                self.warnings.push("合并边界后移除了冲突的小节线".into());
            }
        }
        left.line = line;
        let flow = if first || last {
            Flow::Auto
        } else if left.flow != Flow::Auto {
            left.flow
        } else {
            right.flow
        };
        if [left.flow, right.flow]
            .iter()
            .any(|f| *f != Flow::Auto && *f != flow)
        {
            self.warnings
                .push("合并边界后移除了冲突的断行或分页".into());
        }
        left.flow = flow;
        music.marks.retain_mut(|m| {
            if let MarkKind::Ending { start, end, .. } = &mut m.kind {
                if *start == right.id {
                    *start = left.id;
                }
                if *end == right.id {
                    *end = left.id;
                }
                return start != end;
            }
            true
        });
        Ok(())
    }
}
