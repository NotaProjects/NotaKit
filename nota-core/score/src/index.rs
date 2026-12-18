use crate::*;
use std::collections::{BTreeMap, BTreeSet};

pub struct Location<'a> {
    pub event: &'a Event,
    pub voice: VoiceId,
    pub measure: usize,
    pub order: usize,
    pub grace: Option<EventId>,
}

/// 排序由序列树决定。倚音可作为连线端点，但不打断计时事件间的延音。
#[derive(Default)]
pub struct Index<'a> {
    pub events: BTreeMap<EventId, Location<'a>>,
    pub notes: BTreeMap<NoteId, (EventId, usize)>,
    pub sequence: Vec<EventId>,
    next: BTreeMap<EventId, EventId>,
    ids: BTreeSet<u32>,
    error: Option<String>,
}
impl<'a> Index<'a> {
    fn register<T: Identity>(&mut self, id: T) {
        let n = id.into();
        if n == 0 || n >= u32::MAX / 2 || !self.ids.insert(n) {
            self.error = Some(format!("对象编号 {n} 无效或重复"));
        }
    }
    fn add(&mut self, e: &'a Event, voice: VoiceId, measure: usize, grace: Option<EventId>) {
        self.register(e.id);
        for (i, n) in e.notes().iter().enumerate() {
            self.register(n.id);
            self.notes.insert(n.id, (e.id, i));
        }
        self.events.insert(
            e.id,
            Location {
                event: e,
                voice,
                measure,
                order: self.sequence.len(),
                grace,
            },
        );
        self.sequence.push(e.id);
    }
    fn scan(
        &mut self,
        nodes: &'a [Node],
        voice: VoiceId,
        measure: usize,
        last: &mut Option<EventId>,
    ) {
        for node in nodes {
            let events = match node {
                Node::Event(e) => std::slice::from_ref(e),
                Node::Tuplet(t) => {
                    self.register(t.id);
                    self.scan(&t.children, voice, measure, last);
                    continue;
                }
                Node::Tremolo(t) => {
                    self.register(t.id);
                    &t.events[..]
                }
            };
            for e in events {
                if let Some(previous) = last.replace(e.id) {
                    self.next.insert(previous, e.id);
                }
                for g in &e.before {
                    self.add(g, voice, measure, Some(e.id));
                }
                self.add(e, voice, measure, None);
                for g in &e.after {
                    self.add(g, voice, measure, Some(e.id));
                }
            }
        }
    }
    fn build(m: &'a Music) -> Self {
        let mut idx = Self::default();
        for p in &m.parts {
            idx.register(p.id);
            for s in &p.staves {
                idx.register(s.id);
            }
            for v in &p.voices {
                idx.register(v.id);
            }
        }
        for g in &m.staff_groups {
            idx.register(g.id);
        }
        for b in &m.boundaries {
            idx.register(b.id);
        }
        for g in &m.groups {
            idx.register(g.id);
        }
        for mark in &m.marks {
            idx.register(mark.id);
        }
        let mut tails = BTreeMap::new();
        for (i, bar) in m.measures.iter().enumerate() {
            idx.register(bar.id);
            for (&v, seq) in &bar.voices {
                let mut last = tails
                    .get(&v)
                    .and_then(|&(n, id)| if n == i { Some(id) } else { None });
                if !seq.is_empty() {
                    idx.scan(seq, v, i, &mut last);
                    if let Some(id) = last {
                        tails.insert(v, (i + 1, id));
                    }
                }
            }
        }
        idx
    }
    pub fn next_timed(&self, event: EventId) -> Option<EventId> {
        self.next.get(&event).copied()
    }
    pub fn valid_tie(&self, from: NoteId, to: NoteId) -> bool {
        let (Some(&(a, i)), Some(&(b, j))) = (self.notes.get(&from), self.notes.get(&to)) else {
            return false;
        };
        self.next.get(&a) == Some(&b)
            && self.events[&a].event.notes()[i].pitch == self.events[&b].event.notes()[j].pitch
    }
    pub fn event(&self, id: EventId) -> Result<&Location<'a>> {
        self.events
            .get(&id)
            .ok_or_else(|| format!("找不到事件 {}", id.0))
    }
}
impl Music {
    pub fn index(&self) -> Result<Index<'_>> {
        let mut idx = Index::build(self);
        match idx.error.take() {
            Some(e) => Err(e),
            None => Ok(idx),
        }
    }
    pub fn is_valid_tie(&self, from: NoteId, to: NoteId) -> bool {
        self.index().is_ok_and(|i| i.valid_tie(from, to))
    }
}
impl NotaScore {
    pub fn ids(&self) -> Ids {
        Ids(match &self.body {
            Body::Music(m) => Index::build(m).ids.last().copied(),
            Body::Symbols(s) => s.iter().map(|v| v.id.0).max(),
        }
        .unwrap_or(0))
    }
}
