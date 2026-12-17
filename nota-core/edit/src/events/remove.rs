use crate::session::Transaction;
use crate::Selection;
use nota_score::*;
use std::collections::BTreeSet;

impl Transaction {
    pub(crate) fn delete_events(&mut self, ids: Vec<EventId>) -> Result<()> {
        let selected: BTreeSet<_> = ids.into_iter().collect();
        let music = self.state.score.music_mut()?;
        let index = music.index()?;
        let mut affected = BTreeSet::new();
        for id in &selected {
            let l = index.event(*id)?;
            affected.insert((l.measure, l.voice));
        }
        for (m, voice) in affected {
            crate::bars::blocks::edit_member(music, &mut self.ids, voice, m)?;
            let measure = &mut music.measures[m];
            let seq = measure.voices.get_mut(&voice).ok_or("声部未参与该小节")?;
            remove(seq, &selected)?;
            self.state.selection = Selection {
                measure: Some(measure.id),
                voice: Some(voice),
                ..Default::default()
            };
        }
        Ok(())
    }

    pub(crate) fn delete_note(&mut self, id: NoteId) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let &(event, k) = music.index()?.notes.get(&id).ok_or("找不到单音")?;
        let e = crate::locate::event_mut(music, event)?;
        let EventKind::Chord(notes) = &mut e.kind else {
            return Err("找不到单音".into());
        };
        if notes.len() == 1 {
            return self.delete_events(vec![event]);
        }
        notes.remove(k);
        self.state.selection = Selection {
            events: vec![event],
            ..Default::default()
        };
        Ok(())
    }
}

pub(crate) fn prune(seq: &mut Vec<Node>) {
    seq.retain_mut(|n| match n {
        Node::Tuplet(t) => {
            prune(&mut t.children);
            !t.children.is_empty()
        }
        _ => true,
    });
}

fn remove(seq: &mut Vec<Node>, ids: &BTreeSet<EventId>) -> Result<()> {
    let trim = |e: &mut Event| {
        e.before.retain(|g| !ids.contains(&g.id));
        e.after.retain(|g| !ids.contains(&g.id));
    };
    let mut kept = Vec::with_capacity(seq.len());
    for mut n in seq.drain(..) {
        match &mut n {
            Node::Event(e) => {
                if ids.contains(&e.id) {
                    continue;
                }
                trim(e);
            }
            Node::Tuplet(t) => {
                remove(&mut t.children, ids)?;
                if t.children.is_empty() {
                    continue;
                }
            }
            Node::Tremolo(t) => {
                let a = ids.contains(&t.events[0].id);
                let b = ids.contains(&t.events[1].id);
                if a && b {
                    continue;
                }
                for e in &mut t.events {
                    trim(e);
                }
                if a || b {
                    let mut other = t.events[a as usize].clone();
                    let d = other.duration.as_mut().ok_or("震音缺少时值")?;
                    if d.unit >= 128 {
                        return Err("剩余音无法用标准时值表示，请删除整组震音".into());
                    }
                    d.unit *= 2;
                    n = Node::Event(other);
                }
            }
        }
        kept.push(n);
    }
    *seq = kept;
    Ok(())
}
