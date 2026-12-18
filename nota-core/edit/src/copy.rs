use crate::locate::measure_index;
use crate::session::Transaction;
use nota_score::*;
use std::collections::BTreeMap;

mod fragment;

#[derive(Default)]
struct Remap {
    events: BTreeMap<EventId, EventId>,
    notes: BTreeMap<NoteId, NoteId>,
}

impl Remap {
    fn assign(&mut self, seq: &mut [Node], ids: &mut Ids) {
        for n in seq {
            let events = match n {
                Node::Tuplet(t) => {
                    t.id = ids.alloc();
                    self.assign(&mut t.children, ids);
                    continue;
                }
                Node::Tremolo(t) => {
                    t.id = ids.alloc();
                    &mut t.events[..]
                }
                Node::Event(e) => std::slice::from_mut(e),
            };
            for event in events {
                self.event(event, ids);
                for g in event.before.iter_mut().chain(&mut event.after) {
                    self.event(g, ids);
                }
            }
        }
    }

    fn event(&mut self, e: &mut Event, ids: &mut Ids) {
        let original = e.id;
        e.id = ids.alloc();
        self.events.insert(original, e.id);
        if let EventKind::Chord(notes) = &mut e.kind {
            for note in notes {
                let id = note.id;
                note.id = ids.alloc();
                self.notes.insert(id, note.id);
            }
        }
    }

    // 只复制两个端点都在片段内的关系。
    fn mark(&self, kind: &MarkKind) -> Option<MarkKind> {
        let mut copy = kind.clone();
        match &mut copy {
            MarkKind::Tie { from, to } => {
                *from = *self.notes.get(from)?;
                *to = *self.notes.get(to)?;
            }
            MarkKind::Range { start, end, .. } => {
                *start = *self.events.get(start)?;
                *end = *self.events.get(end)?;
            }
            MarkKind::Lyric { start, end, .. } => {
                *start = *self.events.get(start)?;
                *end = end.and_then(|id| self.events.get(&id).copied());
            }
            MarkKind::Finger { note, .. } => *note = *self.notes.get(note)?,
            MarkKind::Point {
                anchor: Anchor::Before(e) | Anchor::After(e),
                ..
            } => *e = *self.events.get(e)?,
            _ => return None,
        }
        Some(copy)
    }
}

impl Transaction {
    pub(crate) fn expand_repeat(&mut self, group: GroupId) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let i = music
            .groups
            .iter()
            .position(|g| g.id == group && g.kind == BarGroupKind::RepeatBars)
            .ok_or("找不到小节重复组")?;
        let g = music.groups.remove(i);
        self.expand_range(g.voice, g.start, g.end)
    }

    pub(crate) fn expand_bar(&mut self, voice: VoiceId, measure: MeasureId) -> Result<()> {
        let music = self.state.score.music()?;
        let i = measure_index(music, measure)?;
        for g in &music.groups {
            if g.voice == voice
                && g.kind == BarGroupKind::RepeatBars
                && (measure_index(music, g.start)?..=measure_index(music, g.end)?).contains(&i)
            {
                return self.expand_repeat(g.id);
            }
        }
        if !matches!(music.measures[i].voices.get(&voice).map(Vec::as_slice),Some([Node::Event(e)]) if e.kind==EventKind::RepeatBar)
        {
            return Err("所选小节没有重复记号".into());
        }
        self.expand_range(voice, measure, measure)
    }

    fn expand_range(&mut self, voice: VoiceId, start: MeasureId, end: MeasureId) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let first = measure_index(music, start)?;
        let last = measure_index(music, end)?;
        let count = last - first + 1;
        let mut remap = Remap::default();
        let mut extra = vec![];
        for i in first..=last {
            let mut source = i.checked_sub(count).ok_or("没有可展开的来源小节")?;
            let mut seq = loop {
                let seq = music.measures[source]
                    .voices
                    .get(&voice)
                    .filter(|s| !s.is_empty())
                    .ok_or("重复来源为空或缺席")?;
                if !matches!(seq.as_slice(),[Node::Event(e)] if e.kind==EventKind::RepeatBar) {
                    break seq.clone();
                }
                let mut distance = 1;
                for g in &music.groups {
                    if g.voice == voice && g.kind == BarGroupKind::RepeatBars {
                        let a = measure_index(music, g.start)?;
                        let b = measure_index(music, g.end)?;
                        if (a..=b).contains(&source) {
                            distance = b - a + 1;
                            break;
                        }
                    }
                }
                source = source.checked_sub(distance).ok_or("找不到重复来源")?;
            };
            // 链式重复可能多次指向同一原始小节，此时分开重映射。
            if crate::events::groups::edge(&seq[0], false).is_some_and(|id| remap.events.contains_key(&id))
            {
                extra.extend(music.marks.iter().filter_map(|m| remap.mark(&m.kind)));
                remap = Remap::default();
            }
            remap.assign(&mut seq, &mut self.ids);
            music.measures[i].voices.insert(voice, seq);
        }
        extra.extend(music.marks.iter().filter_map(|m| remap.mark(&m.kind)));
        music.marks.extend(extra.into_iter().map(|kind| Mark {
            id: self.ids.alloc(),
            kind,
        }));
        Ok(())
    }
}

impl Transaction {
    pub(crate) fn copy_range(
        &mut self,
        start: EventId,
        end: EventId,
        mut at: crate::Position,
    ) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let first = crate::locate::Slot::find(music, crate::locate::Target::Event(start))?;
        let last = crate::locate::Slot::find(music, crate::locate::Target::Event(end))?;
        if first.measure != last.measure {
            return self.copy_fragment(start, end, first, last, at);
        }
        let (slot, a, b) = crate::events::groups::grouped_range(music, start, end)?;
        let mut nodes = slot.sequence(music)[a..=b].to_vec();
        let mut map = Remap::default();
        map.assign(&mut nodes, &mut self.ids);
        let selected = music
            .index()?
            .sequence
            .iter()
            .filter_map(|e| map.events.get(e).copied())
            .collect();
        let mut kinds: Vec<_> = music
            .marks
            .iter()
            .filter_map(|m| map.mark(&m.kind))
            .collect();
        if at.before.is_none() && at.after.is_none() && at.group.is_none() {
            if at.voice.is_none() && at.measure.is_none() {
                at.after = Some(end);
            } else {
                at.voice.get_or_insert(slot.voice);
                at.measure.get_or_insert(music.measures[slot.measure].id);
            }
        }
        at.stay = true;
        self.insert_nodes(at, selected, nodes)?;
        let voice = self.state.selection.voice.ok_or("未找到粘贴声部")?;
        let music = self.state.score.music_mut()?;
        let staff = music
            .voices()
            .find(|v| v.id == voice)
            .ok_or("找不到粘贴谱表")?
            .staff;
        for kind in &mut kinds {
            if let MarkKind::Point { scope, .. } = kind {
                *scope = match scope {
                    Scope::Voice(_) => Scope::Voice(voice),
                    Scope::Staff(_) => Scope::Staff(staff),
                    Scope::Global => Scope::Global,
                };
            }
        }
        music.marks.extend(kinds.into_iter().map(|kind| Mark {
            id: self.ids.alloc(),
            kind,
        }));
        Ok(())
    }
}

// 剪贴板只携带源片段。小节、事件、音、组和标记的目标 ID 均由当前事务发放。
impl Transaction {
    pub(crate) fn paste_measures(
        &mut self,
        measures: Vec<Vec<(VoiceId, Vec<Node>)>>,
        marks: Vec<Mark>,
        after: MeasureId,
    ) -> Result<()> {
        if measures.is_empty() {
            return Err("没有要粘贴的小节".into());
        }
        let music = self.state.score.music()?;
        let index = measure_index(music, after)? + 1;
        let before = music.measures.get(index).map(|m| m.id);
        let mut map = Remap::default();
        let mut first = None;
        for (offset, mut source) in measures.into_iter().enumerate() {
            self.insert_measure(before, None, false, false)?;
            for (_, seq) in &mut source {
                map.assign(seq, &mut self.ids);
            }
            let target = &mut self.state.score.music_mut()?.measures[index + offset];
            first.get_or_insert(target.id);
            target.voices = source.into_iter().collect();
        }
        let music = self.state.score.music_mut()?;
        let ids: std::collections::BTreeSet<_> = map.events.values().copied().collect();
        let events = music
            .index()?
            .sequence
            .into_iter()
            .filter(|e| ids.contains(e))
            .collect();
        self.state.selection = crate::Selection {
            events,
            measure: first,
            ..Default::default()
        };
        self.paste_marks(map, marks)
    }

    pub(crate) fn paste_events(
        &mut self,
        mut nodes: Vec<Node>,
        marks: Vec<Mark>,
        after: EventId,
    ) -> Result<()> {
        if nodes.is_empty() {
            return Err("没有要粘贴的音符".into());
        }
        let mut map = Remap::default();
        map.assign(&mut nodes, &mut self.ids);
        let at = crate::Position {
            after: Some(after),
            stay: true,
            ..Default::default()
        };
        self.insert_nodes(at, map.events.values().copied().collect(), nodes)?;
        self.paste_marks(map, marks)
    }

    fn paste_marks(&mut self, map: Remap, marks: Vec<Mark>) -> Result<()> {
        let music = self.state.score.music_mut()?;
        for mark in marks {
            let kind = map.mark(&mark.kind).ok_or("无法完整复制跨界记号")?;
            if let MarkKind::Lyric { end: Some(end), .. } = mark.kind {
                if !map.events.contains_key(&end) {
                    return Err("无法截断一字多音".into());
                }
            }
            music.marks.push(Mark {
                id: self.ids.alloc(),
                kind,
            });
        }
        Ok(())
    }
}
