use crate::Selection;
use nota_score::*;

impl Selection {
    pub(crate) fn cleaned(&self, score: &NotaScore) -> Result<Self> {
        let mut out = self.clone();
        let music = match &score.body {
            Body::Symbols(symbols) => {
                return Ok(Selection {
                    mark: out.mark.filter(|id| symbols.iter().any(|s| s.id == *id)),
                    ..Self::default()
                })
            }
            Body::Music(music) => music,
        };
        let index = music.index()?;
        out.events.retain(|id| index.events.contains_key(id));
        out.note = out.note.filter(|id| index.notes.contains_key(id));
        out.group = out.group.filter(|id| {
            music.groups.iter().any(|g| g.id == *id)
                || music.staff_groups.iter().any(|g| g.id == *id)
                || Slot::find(music, Target::Group(*id)).is_ok()
        });
        out.measure = out
            .measure
            .filter(|id| music.measures.iter().any(|m| m.id == *id));
        out.voice = out.voice.filter(|id| music.voices().any(|v| v.id == *id));
        out.mark = out
            .mark
            .filter(|id| music.marks.iter().any(|m| m.id == *id));
        out.boundary = out
            .boundary
            .filter(|id| music.boundaries.iter().any(|b| b.id == *id));
        Ok(out)
    }
}

pub(crate) fn measure_index(music: &Music, target: MeasureId) -> Result<usize> {
    music
        .measures
        .iter()
        .position(|m| m.id == target)
        .ok_or_else(|| "找不到小节".into())
}

#[derive(Clone, Copy)]
pub(crate) enum Target {
    Event(EventId),
    Group(GroupId),
}

#[derive(Clone)]
pub(crate) struct Slot {
    pub measure: usize,
    pub voice: VoiceId,
    pub parents: Vec<usize>,
    pub index: usize,
}

impl Slot {
    pub fn find(music: &Music, target: Target) -> Result<Self> {
        for (measure, m) in music.measures.iter().enumerate() {
            for (&voice, seq) in &m.voices {
                let mut s = Slot {
                    measure,
                    voice,
                    parents: vec![],
                    index: 0,
                };
                if s.search(seq, target) {
                    return Ok(s);
                }
            }
        }
        Err("找不到目标事件或计时组".into())
    }

    fn search(&mut self, seq: &[Node], target: Target) -> bool {
        for (i, n) in seq.iter().enumerate() {
            let matched = match (target, n) {
                (Target::Group(id), Node::Tuplet(t)) => t.id == id,
                (Target::Group(id), Node::Tremolo(t)) => t.id == id,
                (Target::Event(id), _) => events(n)
                    .iter()
                    .any(|e| e.id == id || e.before.iter().chain(&e.after).any(|g| g.id == id)),
                _ => false,
            };
            if matched {
                self.index = i;
                return true;
            }
            if let Node::Tuplet(t) = n {
                self.parents.push(i);
                if self.search(&t.children, target) {
                    return true;
                }
                self.parents.pop();
            }
        }
        false
    }

    pub fn nodes<'m>(&self, music: &'m Music) -> &'m [Node] {
        let mut seq = music.measures[self.measure].voices[&self.voice].as_slice();
        for i in &self.parents {
            let Node::Tuplet(t) = &seq[*i] else {
                unreachable!()
            };
            seq = &t.children;
        }
        seq
    }

    pub fn sequence<'m>(&self, music: &'m mut Music) -> &'m mut Vec<Node> {
        let mut seq = music.measures[self.measure]
            .voices
            .get_mut(&self.voice)
            .unwrap();
        for i in &self.parents {
            let Node::Tuplet(t) = &mut seq[*i] else {
                unreachable!()
            };
            seq = &mut t.children;
        }
        seq
    }
}

pub(crate) fn events(node: &Node) -> &[Event] {
    match node {
        Node::Event(e) => std::slice::from_ref(e),
        Node::Tremolo(t) => &t.events,
        Node::Tuplet(_) => &[],
    }
}

pub(crate) fn event_mut(music: &mut Music, event: EventId) -> Result<&mut Event> {
    let slot = Slot::find(music, Target::Event(event))?;
    let node = &mut slot.sequence(music)[slot.index];
    let events = match node {
        Node::Event(e) => std::slice::from_mut(e),
        Node::Tremolo(t) => &mut t.events[..],
        Node::Tuplet(_) => unreachable!(),
    };
    for e in events {
        if e.id == event {
            return Ok(e);
        }
        if let Some(g) = e
            .before
            .iter_mut()
            .chain(&mut e.after)
            .find(|g| g.id == event)
        {
            return Ok(g);
        }
    }
    Err("找不到事件".into())
}
