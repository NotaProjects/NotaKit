use crate::locate::measure_index;
use crate::session::Transaction;
use crate::Selection;
use nota_score::*;

/// 改写一个小节时保留它两侧的多小节休止。重复记号只允许整组展开或移除。
pub(crate) fn edit_member(
    music: &mut Music,
    ids: &mut Ids,
    voice: VoiceId,
    index: usize,
) -> Result<()> {
    split(music, ids, Some(voice), index, false)
}

pub(crate) fn split(
    music: &mut Music,
    ids: &mut Ids,
    voice: Option<VoiceId>,
    i: usize,
    insert: bool,
) -> Result<()> {
    for g in std::mem::take(&mut music.groups) {
        let left = measure_index(music, g.start)?;
        let right = measure_index(music, g.end)?;
        if voice.is_some_and(|v| v != g.voice) || i < left || i > right || (insert && i == left) {
            music.groups.push(g);
            continue;
        }
        if g.kind == BarGroupKind::RepeatBars {
            return Err("请先展开或移除整组小节重复".into());
        }
        let start = i + usize::from(!insert);
        let keep_left = i - left >= 2;
        if keep_left {
            music.groups.push(BarGroup {
                end: music.measures[i - 1].id,
                ..g.clone()
            });
        }
        if start < right {
            let id = if keep_left { ids.alloc() } else { g.id };
            music.groups.push(BarGroup {
                id,
                start: music.measures[start].id,
                ..g
            });
        }
    }
    Ok(())
}

pub(crate) fn confirm_sources(music: &Music, index: usize, insert: bool) -> Result<()> {
    for (i, m) in music.measures.iter().enumerate() {
        if i < index || !insert && i == index {
            continue;
        }
        for (&voice, seq) in &m.voices {
            if !matches!(seq.as_slice(),[Node::Event(e)] if e.kind==EventKind::RepeatBar) {
                continue;
            }
            let mut span = 1;
            for g in &music.groups {
                if g.voice != voice || g.kind != BarGroupKind::RepeatBars {
                    continue;
                }
                let a = measure_index(music, g.start)?;
                let b = measure_index(music, g.end)?;
                if (a..=b).contains(&i) {
                    span = b - a + 1;
                    break;
                }
            }
            let Some(source) = i.checked_sub(span) else {
                continue;
            };
            if (index > source || !insert && index == source)
                && music.measures[source]
                    .voices
                    .get(&voice)
                    .is_some_and(|s| !s.is_empty())
            {
                return Err(format!(
                    "第 {} 小节的重复来源将改变，请先展开或确认保留相对引用",
                    i + 1
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn clear(music: &mut Music, g: &BarGroup) -> Result<()> {
    let start = measure_index(music, g.start)?;
    let end = measure_index(music, g.end)?;
    for m in &mut music.measures[start..=end] {
        m.voices.insert(g.voice, Vec::new());
    }
    Ok(())
}

impl Transaction {
    pub(crate) fn group_bars(
        &mut self,
        voice: VoiceId,
        start: MeasureId,
        end: MeasureId,
        kind: BarGroupKind,
    ) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let a = measure_index(music, start)?;
        let b = measure_index(music, end)?;
        if b <= a {
            return Err("跨小节分组至少包含两个小节".into());
        }
        for i in a..=b {
            edit_member(music, &mut self.ids, voice, i)?;
            let content = match kind {
                BarGroupKind::MultiRest => EventKind::BarRest,
                BarGroupKind::RepeatBars => EventKind::RepeatBar,
            };
            music.measures[i].voices.insert(
                voice,
                vec![Node::Event(Event::new(self.ids.alloc(), content, None))],
            );
        }
        let id = self.ids.alloc();
        music.groups.push(BarGroup {
            id,
            voice,
            start,
            end,
            kind,
        });
        self.state.selection = Selection {
            voice: Some(voice),
            group: Some(id),
            ..Default::default()
        };
        Ok(())
    }

    pub(crate) fn set_absent(&mut self, id: MeasureId, v: VoiceId, absent: bool) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let i = measure_index(music, id)?;
        if absent {
            if music.marks.iter().any(|m|matches!(m.kind,MarkKind::Point{scope:Scope::Voice(voice),anchor:Anchor::Fixed(measure,_)|Anchor::Start(measure)|Anchor::End(measure),..} if voice==v && measure==id)){
                return Err("本声部还有固定记号，请先移除或移动".into());
            }
            edit_member(music, &mut self.ids, v, i)?;
            music.measures[i].voices.remove(&v);
        } else {
            music.measures[i].voices.entry(v).or_default();
        }
        Ok(())
    }
}
