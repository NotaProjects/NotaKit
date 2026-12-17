use super::*;
use std::{collections::BTreeSet, mem};

fn last_event(nodes: &mut [Node]) -> Option<&mut Event> {
    match nodes.last_mut()? {
        Node::Event(e) => Some(e),
        Node::Tuplet(t) => last_event(&mut t.children),
        Node::Tremolo(t) => Some(&mut t.events[1]),
    }
}
impl Lane<'_, '_> {
    pub(super) fn last(&mut self, at: usize) -> Parsed<&mut Event> {
        last_event(&mut self.nodes).ok_or((at, "本小节内没有前一个事件".into()))
    }
    pub(super) fn tie(&mut self, at: usize, k: Option<usize>) -> Parsed<()> {
        if self.grace || !self.ties.is_empty() {
            return Err((at, "延音线起点重复或落在倚音上".into()));
        }
        let [note] = self.last(at)?.notes() else {
            return Err((at, "和弦请将延音线写在尖括号内对应音高后面".into()));
        };
        let note = note.clone();
        self.ties.push((note, k));
        self.tie_at = at;
        Ok(())
    }
    fn resolve_ties(&mut self, at: usize, notes: &[Note]) -> Parsed<()> {
        let mut used = BTreeSet::new();
        let mut ties = mem::take(&mut self.ties);
        // Reserve explicit destinations before matching duplicate pitches by order.
        ties.sort_by_key(|(_, k)| k.is_none());
        for (from, k) in ties {
            let dest = if let Some(pos) = k {
                notes.get(pos - 1)
            } else {
                notes
                    .iter()
                    .find(|n| n.pitch == from.pitch && !used.contains(&n.id))
            };
            let to = dest
                .filter(|n| n.pitch == from.pitch && used.insert(n.id))
                .ok_or((at, "延音目标越界、重复或音高拼写不同".into()))?;
            self.mark(MarkKind::Tie {
                from: from.id,
                to: to.id,
            });
        }
        Ok(())
    }

    pub(super) fn push(
        &mut self,
        at: usize,
        mut event: Event,
        ties: Vec<(Note, Option<usize>)>,
    ) -> Parsed<()> {
        if self.vacant.is_some() {
            return Err((at, "!empty 或 !absent 后不能再写音符".into()));
        }
        self.measure(at)?;
        if self.grace {
            if event.notes().is_empty() || !ties.is_empty() {
                return Err((at, "倚音须为有音高且不带延音线的音组".into()));
            }
        } else {
            self.resolve_ties(at, event.notes())?;
            self.ties = ties;
            self.tie_at = at;
            event.before = mem::take(&mut self.before);
        }
        event.staff = self.display;
        for cmd in mem::take(&mut self.pending) {
            match cmd.name.as_str() {
                "accidental" | "courtesy" | "finger" | "head" => self.note_mark(cmd, &mut event)?,
                "hidden" => {
                    if event.hidden || !matches!(event.kind, EventKind::Rest | EventKind::BarRest) {
                        return Err((cmd.at, "!hidden 只能用于单个休止符或整小节休止".into()));
                    }
                    event.hidden = true;
                }
                "lyric" => self.lyrics(cmd, event.id, None),
                _ => self.point(cmd, Anchor::Before(event.id)),
            }
        }
        self.history.push((event.id, self.grace));
        self.nodes.push(Node::Event(event));
        Ok(())
    }

    fn note_mark(&mut self, cmd: Command, event: &mut Event) -> Parsed<()> {
        // 指法文字即使写成 "note=2" 也只是文字，选音参数另占一项。
        let index = usize::from(cmd.name != "courtesy");
        let k = cmd
            .args
            .get(index)
            .and_then(|a| a.strip_prefix("note="))
            .and_then(header::positive)
            .unwrap_or(1);
        let note = match &mut event.kind {
            EventKind::Chord(notes) => notes.get_mut(k as usize - 1),
            _ => None,
        }
        .ok_or((cmd.at, format!("第 {k} 个单音不存在")))?;
        if cmd.name == "head" {
            if note.head != Notehead::Normal {
                return Err((cmd.at, "同一个音不能指定两次符头".into()));
            }
            note.head = rules::HEADS
                .iter()
                .find(|(name, _)| *name == cmd.args[0])
                .ok_or((cmd.at, "未知符头形状".into()))?
                .1;
        } else if cmd.name == "finger" {
            self.mark(MarkKind::Finger {
                note: note.id,
                text: cmd.args[0].clone(),
            });
        } else {
            if note.accidental != Accidental::Auto {
                return Err((cmd.at, "变音显示要求重复".into()));
            }
            note.accidental = if cmd.name == "courtesy" {
                Accidental::Courtesy
            } else {
                if ["bb", "b", "n", "#", "##"][(note.pitch.alter + 2) as usize] != cmd.args[0] {
                    return Err((cmd.at, "变音记号与音高拼写不符".into()));
                }
                Accidental::Force
            };
        }
        Ok(())
    }
}
