use super::repeats::Repeats;
use crate::{Anchor, Body, Mark, MarkId, MarkKind, Music, NotaScore, Result};
use std::collections::{BTreeMap, BTreeSet};

// A jump takes effect once. A second pass takes the final ending of each repeat.
#[derive(Default)]
struct JumpState {
    taken: BTreeSet<MarkId>,
    stop_at_fine: bool,
    coda: Option<MarkId>,
}

struct Navigation<'a> {
    by_measure: Vec<Vec<&'a Mark>>,
    targets: BTreeMap<MarkId, usize>,
}

impl<'a> Navigation<'a> {
    fn new(music: &'a Music) -> Result<Self> {
        let indices: BTreeMap<_, _> = music
            .measures
            .iter()
            .enumerate()
            .map(|(i, m)| (m.id, i))
            .collect();
        let mut by_measure = vec![Vec::new(); music.measures.len()];
        let mut targets = BTreeMap::new();
        for mark in &music.marks {
            let MarkKind::Navigation { anchor, .. } = mark.kind else {
                continue;
            };
            let id = match anchor {
                Anchor::Start(id) | Anchor::Fixed(id, _) | Anchor::End(id) => id,
                _ => return Err("跳转记号需要固定的小节或拍位".into()),
            };
            let &index = indices.get(&id).ok_or("跳转记号的小节不存在")?;
            if matches!(anchor, Anchor::Start(_)) {
                targets.insert(mark.id, index);
            } else {
                by_measure[index].push(mark);
            }
        }
        for marks in &mut by_measure {
            marks.sort_by_key(|mark| {
                match mark.kind {
                    MarkKind::Navigation {
                        anchor: Anchor::Fixed(_, t),
                        ..
                    } => Some(t),
                    _ => None,
                }
                .map_or((true, crate::Fraction::ZERO), |t| (false, t))
            });
        }
        Ok(Self {
            by_measure,
            targets,
        })
    }

    fn target(&self, i: usize, id: Option<MarkId>) -> Result<usize> {
        id.and_then(|id| self.targets.get(&id).copied())
            .ok_or_else(|| format!("第 {} 小节找不到跳转目标", i + 1))
    }
}

/// Returns one-based measure numbers, leaving the written order untouched.
pub fn play_order(score: &NotaScore) -> Result<Vec<usize>> {
    Ok(visits(score)?.into_iter().map(|v| v.index + 1).collect())
}

pub(super) struct Visit {
    pub index: usize,
    pub until: Option<crate::Fraction>,
}

pub(super) fn visits(score: &NotaScore) -> Result<Vec<Visit>> {
    let Body::Music(music) = &score.body else {
        return Ok(vec![]);
    };
    let n = music.measures.len();
    let plan = Repeats::new(music)?;
    let navigation = Navigation::new(music)?;
    let mut jump = JumpState::default();
    let mut passes = vec![1; n + 1];
    let mut order = vec![];
    let mut i = 0;
    let mut visits = 0;
    'play: while i < n {
        visits += 1;
        if visits > 100_000 {
            return Err(format!("第 {} 小节，反复或跳转超出演奏顺序上限", i + 1));
        }
        let returning = !jump.taken.is_empty();
        let selected = plan.endings[i].is_none_or(|ending| {
            let pass = ending.repeat_end.map_or(1, |end| {
                if returning {
                    plan.ends[end].unwrap().count
                } else {
                    passes[end]
                }
            });
            ending.passes.contains(&pass)
        });

        let mut command = None;
        if selected {
            order.push(Visit {
                index: i,
                until: None,
            });
            for mark in &navigation.by_measure[i] {
                let MarkKind::Navigation {
                    name,
                    target,
                    coda,
                    anchor,
                    ..
                } = &mark.kind
                else {
                    continue;
                };
                let cut = match anchor {
                    Anchor::Fixed(_, t) => Some(*t),
                    _ => None,
                };
                match name.as_str() {
                    "fine" if jump.stop_at_fine => {
                        order.last_mut().unwrap().until = cut;
                        break 'play;
                    }
                    "toCoda" if jump.coda.is_some() && jump.coda == *coda => {
                        order.last_mut().unwrap().until = cut;
                        i = navigation.target(i, jump.coda.take())?;
                        continue 'play;
                    }
                    "dc" | "ds" | "dcAlCoda" | "dsAlCoda" | "dcAlFine" | "dsAlFine"
                        if !jump.taken.contains(&mark.id) =>
                    {
                        command = Some((mark.id, name, *target, *coda));
                    }
                    _ => {}
                }
            }
        }
        if !returning {
            // 未走第一房时，本遍可能还要经过第二房后再回跳。
            // 先结算内层的最后一个房号，再处理同处的外层反复线。
            let boundary = i + 1;
            let tail = plan.endings[i]
                .and_then(|ending| ending.repeat_end)
                .filter(|&end| {
                    end < boundary && plan.ends[end].is_some_and(|r| r.tail == boundary)
                });
            for end in tail.into_iter().chain([boundary]) {
                let Some(repeat) = plan.ends[end] else {
                    continue;
                };
                if boundary < repeat.tail && (!selected || passes[end] == repeat.count) {
                    continue;
                }
                if passes[end] < repeat.count {
                    passes[end] += 1;
                    i = repeat.first;
                    continue 'play;
                }
                passes[end] = 1;
            }
        }
        if let Some((id, name, target, coda)) = command {
            jump.taken.insert(id);
            jump.stop_at_fine = name.ends_with("AlFine");
            if name.ends_with("AlCoda") {
                navigation.target(i, coda)?;
                jump.coda = coda;
            } else {
                jump.coda = None;
            }
            i = if name.starts_with("ds") {
                navigation.target(i, target)?
            } else {
                0
            };
        } else {
            i += 1;
        }
    }
    Ok(order)
}

pub(super) fn check_directives(music: &Music, result: &mut super::Timing) {
    let mut fine = false;
    let mut codas = BTreeSet::new();
    for mark in &music.marks {
        if let MarkKind::Navigation { name, coda, .. } = &mark.kind {
            fine |= name == "fine";
            if name == "toCoda" {
                codas.insert(coda);
            }
        }
    }
    for mark in &music.marks {
        let MarkKind::Navigation {
            name,
            coda,
            anchor: Anchor::End(measure),
            ..
        } = &mark.kind
        else {
            continue;
        };
        let missing = match name.as_str() {
            "dcAlFine" | "dsAlFine" if !fine => "Fine",
            "dcAlCoda" | "dsAlCoda" if !codas.contains(coda) => "To Coda",
            _ => continue,
        };
        result.issues.push(super::TimeIssue {
            mark: Some(mark.id),
            ..super::TimeIssue::at(
                *measure,
                super::TimeIssueKind::MissingDirective,
                format!("尚未设置对应的 {missing} 记号"),
            )
        });
    }
}
