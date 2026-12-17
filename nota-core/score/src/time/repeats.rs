use super::{TimeIssue, TimeIssueKind, Timing};
use crate::{Barline, MarkKind, Music, Result};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug)]
pub(super) struct Repeat {
    pub first: usize,
    pub count: u16,
    /// End of all alternative endings, which can extend beyond the printed repeat line.
    pub tail: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Ending<'a> {
    pub passes: &'a [u16],
    pub repeat_end: Option<usize>,
}

/// Indexed by boundary. Each repeat uses [first, end) in zero-based measure indices.
pub(super) struct Repeats<'a> {
    pub ends: Vec<Option<Repeat>>,
    pub unmatched: Vec<usize>,
    pub endings: Vec<Option<Ending<'a>>>,
}

impl<'a> Repeats<'a> {
    pub fn new(music: &'a Music) -> Result<Self> {
        let n = music.measures.len();
        if music.boundaries.len() != if n == 0 { 0 } else { n + 1 } {
            return Err("小节与边界数不符".into());
        }
        let mut stack = vec![];
        let mut ends = vec![None; n + 1];
        let mut index = BTreeMap::new();
        for (i, boundary) in music.boundaries.iter().enumerate() {
            index.insert(boundary.id, i);
            if let Barline::Repeat { start, end } = boundary.line {
                if let Some(count) = end {
                    if count < 2 || i == 0 || i > n {
                        return Err(format!("第 {i} 小节结束反复无效"));
                    }
                    ends[i] = Some(Repeat {
                        first: stack.pop().unwrap_or(0),
                        count,
                        tail: i,
                    });
                }
                if start {
                    if i >= n {
                        return Err("末尾不能开始反复".into());
                    }
                    stack.push(i);
                }
            }
        }
        let mut endings: Vec<Option<Ending>> = vec![None; n];
        let mut ranges = vec![];
        for mark in &music.marks {
            if let MarkKind::Ending { start, end, passes } = &mark.kind {
                let first = *index.get(start).ok_or("房号起点不存在")?;
                let last = *index.get(end).ok_or("房号终点不存在")?;
                if first >= last || last > n {
                    return Err("房号范围无效".into());
                }
                ranges.push((first, last, passes));
            }
        }
        ranges.sort_by_key(|(first, _, _)| *first);
        for (first, last, passes) in ranges {
            // 第二房可以紧接反复线，也可以与第一房之间隔着房号外的新小节。
            // 不跨越另一条反复线去认领房号。内层第二房的末尾可同时是外层结束反复。
            let previous = if passes.contains(&1) {
                None
            } else {
                (1..=first)
                    .rev()
                    .find(|&i| matches!(music.boundaries[i].line, Barline::Repeat { .. }))
                    .filter(|&i| {
                        ends[i].is_some()
                            && (i == first
                                || endings[i - 1].is_some_and(|e| e.repeat_end == Some(i)))
                    })
            };
            let repeat_end = previous.or_else(|| {
                if ends[last].is_some() {
                    Some(last)
                } else {
                    first
                        .checked_sub(1)
                        .and_then(|i| endings[i]?.repeat_end)
                        .or_else(|| (last..=n).find(|&i| ends[i].is_some_and(|r| r.first <= first)))
                }
            });
            if let Some(end) = repeat_end {
                if let Some(repeat) = &mut ends[end] {
                    repeat.tail = repeat.tail.max(last);
                }
            }
            endings[first..last].fill(Some(Ending { passes, repeat_end }));
        }
        Ok(Self {
            ends,
            unmatched: stack,
            endings,
        })
    }

    pub fn check_passes(&self, music: &Music, result: &mut Timing) {
        let mut seen = BTreeMap::<usize, BTreeSet<u16>>::new();
        for (i, ending) in self.endings.iter().enumerate() {
            let Some(ending) = ending else { continue };
            if let Some(end) = ending.repeat_end {
                seen.entry(end).or_default().extend(ending.passes);
            } else if i == 0 || self.endings[i - 1].is_none() {
                result.issues.push(TimeIssue::at(
                    music.measures[i].id,
                    TimeIssueKind::MissingPass,
                    "房号缺少对应的反复线",
                ));
            }
        }
        for (end, passes) in seen {
            let Some(repeat) = self.ends[end] else {
                continue;
            };
            if passes.len() != usize::from(repeat.count)
                || passes.first() != Some(&1)
                || passes.last() != Some(&repeat.count)
            {
                result.issues.push(TimeIssue::at(
                    music.measures[end - 1].id,
                    TimeIssueKind::MissingPass,
                    "房号与反复遍次不一致",
                ));
            }
        }
    }
}
