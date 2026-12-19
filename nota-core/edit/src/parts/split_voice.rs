use crate::session::Transaction;
use crate::NewStaff;
use nota_score::*;
use std::collections::BTreeSet;

impl Transaction {
    pub(crate) fn split_voice(
        &mut self,
        start: EventId,
        end: EventId,
        name: String,
        staff: Option<NewStaff>,
    ) -> Result<()> {
        let music = self.state.score.music_mut()?;
        crate::intents::split_range(music, start, end)?;
        let source = music.index()?.event(start)?.voice;
        let part = music
            .parts
            .iter()
            .find(|p| p.voices.iter().any(|v| v.id == source))
            .ok_or("找不到分部")?;
        let original = part
            .voices
            .iter()
            .find(|v| v.id == source)
            .ok_or("找不到声部")?
            .staff;
        match staff {
            None => self.add_voice(original, name)?,
            Some(new) => {
                let id = if new.brace {
                    part.id
                } else {
                    let id = self.ids.alloc();
                    music.parts.push(Part {
                        instrument: None,
                        id,
                        name: String::new(),
                        staves: vec![],
                        voices: vec![],
                    });
                    id
                };
                self.add_staff(id, new.name, name, new.clef)?;
            }
        }
        let voice = self.state.selection.voice.ok_or("找不到新建声部")?;
        self.move_to_voice(start, end, voice)
    }
}

pub(crate) fn assign_names<'a>(
    names: impl Iterator<Item = &'a mut String>,
    prefix: &str,
) -> Result<()> {
    let mut empty = vec![];
    let mut used = BTreeSet::new();
    for name in names {
        if name.is_empty() {
            empty.push(name);
        } else if !used.insert(name.as_str()) {
            return Err(format!("名称 {name} 已存在"));
        }
    }
    if empty.len() + used.len() < 2 {
        return Ok(());
    }
    let mut n = 0;
    for name in empty {
        loop {
            n += 1;
            let next = format!("{prefix}{n}");
            if !used.contains(next.as_str()) {
                *name = next;
                break;
            }
        }
    }
    Ok(())
}
