use super::*;
use crate::locate::measure_index;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MeasureAction {
    Before,
    After,
    Delete,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RepeatPolicy {
    Relative,
    Expand,
}
#[derive(Serialize, Debug)]
pub struct Repeat {
    pub voice: VoiceId,
    pub measure: MeasureId,
    pub group: Option<GroupId>,
    pub measures: Vec<MeasureId>,
}
#[derive(Serialize, Debug)]
pub struct MeasurePreview {
    pub measure: MeasureId,
    pub affected: Vec<Repeat>,
    pub policies: Vec<RepeatPolicy>,
}

fn repeat(m: &Music, i: usize, voice: VoiceId) -> Result<Option<Repeat>> {
    let measure = &m.measures[i];
    if !matches!(measure.voices.get(&voice).map(Vec::as_slice),Some([Node::Event(e)]) if e.kind==EventKind::RepeatBar)
    {
        return Ok(None);
    }
    for g in m
        .groups
        .iter()
        .filter(|g| g.voice == voice && g.kind == BarGroupKind::RepeatBars)
    {
        let (a, b) = (measure_index(m, g.start)?, measure_index(m, g.end)?);
        if (a..=b).contains(&i) {
            return Ok(Some(Repeat {
                voice,
                measure: measure.id,
                group: Some(g.id),
                measures: m.measures[a..=b].iter().map(|bar| bar.id).collect(),
            }));
        }
    }
    Ok(Some(Repeat {
        voice,
        measure: measure.id,
        group: None,
        measures: vec![measure.id],
    }))
}
pub fn repeat_at(m: &Music, measure: MeasureId, voice: VoiceId) -> Result<Option<Repeat>> {
    repeat(m, measure_index(m, measure)?, voice)
}

pub(crate) fn affected_repeats(m: &Music, index: usize, insert: bool) -> Result<Vec<Repeat>> {
    let mut result = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for (i, bar) in m.measures.iter().enumerate().skip(index) {
        for &voice in bar.voices.keys() {
            let Some(r) = repeat(m, i, voice)? else {
                continue;
            };
            // 插入分割整组或删除组内任何一节（包括最后一节）必须先展开。
            let split = r.group.is_some() && (i == index && (!insert || r.measures[0] != bar.id));
            let shifted = (insert || i != index)
                && i.checked_sub(r.measures.len()).is_some_and(|source| {
                    (source < index || !insert && source == index)
                        && m.measures[source]
                            .voices
                            .get(&voice)
                            .is_some_and(|seq| !seq.is_empty())
                });
            if (split || shifted) && r.group.is_none_or(|g| seen.insert(g)) {
                result.push(r)
            }
        }
    }
    Ok(result)
}
pub fn preview_measure(
    m: &Music,
    measure: MeasureId,
    action: MeasureAction,
) -> Result<MeasurePreview> {
    let i = measure_index(m, measure)? + usize::from(action == MeasureAction::After);
    let insert = action != MeasureAction::Delete;
    let affected = affected_repeats(m, i, insert)?;
    let mut policies = vec![];
    if !affected.is_empty() {
        policies.push(RepeatPolicy::Expand);
        if !affected.iter().any(|r| {
            r.group.is_some()
                && r.measures.contains(&measure)
                && match action {
                    MeasureAction::Before => r.measures.first() != Some(&measure),
                    MeasureAction::After => r.measures.last() != Some(&measure),
                    MeasureAction::Delete => true,
                }
        }) {
            policies.push(RepeatPolicy::Relative)
        }
    }
    Ok(MeasurePreview {
        measure,
        affected,
        policies,
    })
}
pub(crate) fn measure_commands(
    m: &Music,
    measure: MeasureId,
    action: MeasureAction,
    voice: Option<VoiceId>,
    policy: Option<RepeatPolicy>,
) -> Result<Vec<Command>> {
    let preview = preview_measure(m, measure, action)?;
    let mut commands = vec![];
    if !preview.affected.is_empty() {
        let choice = policy
            .filter(|p| preview.policies.contains(p))
            .ok_or("请先展开受影响的重复或确认保留相对引用")?;
        if choice == RepeatPolicy::Expand {
            for r in preview.affected {
                commands.push(if let Some(group) = r.group {
                    Command::ExpandRepeat { group }
                } else {
                    Command::ExpandBar {
                        voice: r.voice,
                        measure: r.measure,
                    }
                })
            }
        }
    }
    let keep_relative = policy == Some(RepeatPolicy::Relative);
    commands.push(if action == MeasureAction::Delete {
        Command::DeleteMeasure {
            measure,
            keep_relative,
            cascade: false,
        }
    } else {
        let i = measure_index(m, measure)? + usize::from(action == MeasureAction::After);
        Command::InsertMeasure {
            before: m.measures.get(i).map(|b| b.id),
            voice,
            keep_relative,
        }
    });
    Ok(commands)
}
