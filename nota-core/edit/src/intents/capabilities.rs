use super::tuplets::{groups, Tuplets};
use crate::{
    events::groups::{grouped_range, range, slot_range, whole_groups},
    locate::measure_index,
    EditorSession,
};
use nota_score::*;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionCapabilities {
    pub link: Option<String>,
    pub linked: Option<MarkId>,
    pub tuplet: Option<String>,
    pub tuplets: Tuplets,
    pub grace: Option<String>,
    pub after_grace: Option<String>,
    pub insert_grace: Option<String>,
    pub split: Option<String>,
    pub group_bars: Result<BarRange>,
    pub input_duration: bool,
    pub max_dotted_unit: u16,
}

#[derive(Serialize)]
pub struct BarRange {
    pub voice: VoiceId,
    pub start: MeasureId,
    pub end: MeasureId,
}

type Span = (crate::locate::Slot, usize, usize);
pub(crate) fn grace_range(music: &Music, start: EventId, end: EventId, after: bool) -> Result<()> {
    grace(music, range(music, start, end)?, after)
}
fn grace(music: &Music, (slot, a, b): Span, after: bool) -> Result<()> {
    let seq = slot.nodes(music);
    for node in &seq[a..=b] {
        let Node::Event(e) = node else {
            return Err("请先拆开计时组，再转为倚音".into());
        };
        if e.notes().is_empty() || !e.before.is_empty() || !e.after.is_empty() {
            return Err("倚音需要不含子倚音的有音高事件".into());
        }
    }
    let host = if after {
        a.checked_sub(1).ok_or("后倚音前面没有主音")?
    } else {
        b + 1
    };
    if !matches!(seq.get(host),Some(Node::Event(e)) if !e.notes().is_empty()) {
        return Err("请选择有相邻主音的片段".into());
    }
    Ok(())
}

pub(crate) fn split_range(music: &Music, start: EventId, end: EventId) -> Result<()> {
    split(music, grouped_range(music, start, end)?)
}
fn split(music: &Music, (slot, _, b): Span) -> Result<()> {
    if !slot.parents.is_empty() {
        return Err("请完整选择一个计时组再换声部".into());
    }
    let seq = slot.nodes(music);
    if b + 1 < seq.len()
        && seq[..=b]
            .iter()
            .any(|n| matches!(n,Node::Event(e) if e.duration.is_none()))
    {
        return Err("无法为依赖拍位的事件生成空隙".into());
    }
    editable(music, slot.voice, slot.measure, slot.measure)
}

fn editable(music: &Music, voice: VoiceId, a: usize, b: usize) -> Result<()> {
    for g in &music.groups {
        if g.voice == voice
            && g.kind == BarGroupKind::RepeatBars
            && measure_index(music, g.start)? <= b
            && measure_index(music, g.end)? >= a
        {
            return Err("请先展开或移除整组小节重复".into());
        }
    }
    Ok(())
}

impl EditorSession {
    pub fn capabilities(&self, events: &[EventId]) -> Result<SelectionCapabilities> {
        let m = self.score().music()?;
        let idx = self.positions.get_or_init(|| super::Positions::new(m));
        let span = idx.contiguous(events);
        let first = events.first().map(|&id| idx.event(id)).transpose()?;
        let group_bars = span.clone().and_then(|(start, end)| {
            let a = &idx.event(start)?.slot;
            let b = &idx.event(end)?.slot;
            if a.measure >= b.measure {
                return Err("跨小节分组至少包含两个小节".into());
            }
            editable(m, a.voice, a.measure, b.measure)?;
            Ok(BarRange {
                voice: a.voice,
                start: m.measures[a.measure].id,
                end: m.measures[b.measure].id,
            })
        });
        let tuplets = if span.is_ok() {
            groups(m, idx, events)?
        } else {
            Tuplets::default()
        };
        let insert_grace = if events.len() == 1 && first.is_some_and(|l| l.host) {
            None
        } else {
            Some("请选择一个有音高的主音".into())
        };
        let slots = span.and_then(|(a, b)| {
            slot_range(
                m,
                a,
                b,
                idx.event(a)?.slot.clone(),
                idx.event(b)?.slot.clone(),
            )
        });
        Ok(SelectionCapabilities {
            link: idx.slur(events).err(),
            linked: events.first().and_then(|id| idx.links.get(id)).copied(),
            tuplet: slots
                .clone()
                .and_then(|(s, a, b)| written_duration(&s.nodes(m)[a..=b]))
                .err(),
            tuplets,
            grace: slots.clone().and_then(|s| grace(m, s, false)).err(),
            after_grace: slots.clone().and_then(|s| grace(m, s, true)).err(),
            insert_grace,
            split: slots.and_then(|s| split(m, whole_groups(m, s)?)).err(),
            group_bars,
            // 最短可补的休止为 128 分，因此默认录入附点至 64 分为止。
            max_dotted_unit: 64,
            input_duration: events.is_empty()
                || events.len() == 1 && first.is_some_and(|l| l.blank),
        })
    }
}
