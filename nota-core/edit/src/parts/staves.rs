use crate::session::Transaction;
use crate::Selection;
use nota_score::*;
use std::collections::BTreeSet;

impl Transaction {
    pub(crate) fn add_voice(&mut self, staff: StaffId, name: String) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let p = music
            .parts
            .iter_mut()
            .find(|p| p.staves.iter().any(|s| s.id == staff))
            .ok_or("找不到谱表")?;
        let id = self.ids.alloc();
        p.voices.push(Voice {
            id,
            staff,
            name,
            instrument: None,
        });
        super::split_voice::assign_names(
            p.voices
                .iter_mut()
                .filter(|v| v.staff == staff)
                .map(|v| &mut v.name),
            "v",
        )?;
        self.state.selection = Selection {
            voice: Some(id),
            ..Default::default()
        };
        Ok(())
    }
    pub(crate) fn add_staff(
        &mut self,
        part: PartId,
        name: String,
        voice: String,
        clef: Clef,
    ) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let p = music
            .parts
            .iter_mut()
            .find(|p| p.id == part)
            .ok_or("找不到分部")?;
        let id = self.ids.alloc();
        let mut staves: Vec<_> = p.staves.iter().map(|s| s.id).collect();
        p.staves.push(Staff { id, name, clef });
        if !staves.is_empty() {
            if let Some(brace) = music
                .staff_groups
                .iter_mut()
                .find(|g| g.brace && g.staves == staves)
            {
                brace.staves.push(id);
            } else {
                staves.push(id);
                music.staff_groups.push(StaffGroup {
                    id: self.ids.alloc(),
                    brace: true,
                    staves,
                });
            }
        }
        super::split_voice::assign_names(
            music
                .parts
                .iter_mut()
                .flat_map(|p| p.staves.iter_mut())
                .map(|s| &mut s.name),
            "s",
        )?;
        self.add_voice(id, voice)
    }

    pub(crate) fn delete_staves(&mut self, staves: BTreeSet<StaffId>) -> Result<()> {
        let music = self.state.score.music_mut()?;
        if staves.is_empty() || !music.staves().any(|s| staves.contains(&s.id)) {
            return Err("找不到谱表".into());
        }
        if music.staves().all(|s| staves.contains(&s.id)) {
            return Err("请保留最后一条谱表".into());
        }
        let parts = super::staff_groups::DerivedParts::capture(music)?;
        let voices = music
            .voices()
            .filter(|v| staves.contains(&v.staff))
            .map(|v| v.id)
            .collect();
        for p in &mut music.parts {
            p.staves.retain(|s| !staves.contains(&s.id));
        }
        music.parts.retain(|p| !p.staves.is_empty());
        music.staff_groups.retain_mut(|g| {
            g.staves.retain(|id| !staves.contains(id));
            g.staves.len() >= 2
        });
        for m in &mut music.measures {
            for seq in m.voices.values_mut() {
                clear_display(seq, &staves);
            }
        }
        self.drop_voices(voices)?;
        parts.rebuild(self.state.score.music_mut()?, &mut self.ids)
    }

    pub(crate) fn drop_voices(&mut self, voices: BTreeSet<VoiceId>) -> Result<()> {
        let music = self.state.score.music_mut()?;
        for p in &mut music.parts {
            let affected = p
                .voices
                .iter()
                .filter(|v| voices.contains(&v.id))
                .map(|v| v.staff)
                .collect::<BTreeSet<_>>();
            p.voices.retain(|v| !voices.contains(&v.id));
            for staff in &p.staves {
                if affected.contains(&staff.id) && !p.voices.iter().any(|v| v.staff == staff.id) {
                    p.voices.push(Voice {
                        instrument: None,
                        id: self.ids.alloc(),
                        name: String::new(),
                        staff: staff.id,
                    });
                }
            }
        }
        music.groups.retain(|g| !voices.contains(&g.voice));
        if music.voices().next().is_none() {
            let p = music.parts.first_mut().ok_or("请保留最后一个分部")?;
            p.voices.push(Voice {
                instrument: None,
                id: self.ids.alloc(),
                name: String::new(),
                staff: p.staves[0].id,
            });
        }
        let fallback = music.voices().next().unwrap().id;
        for m in &mut music.measures {
            m.voices.retain(|id, _| !voices.contains(id));
            if m.voices.is_empty() {
                m.voices.insert(fallback, vec![]);
            }
        }
        self.state.selection = Selection {
            voice: Some(fallback),
            ..Default::default()
        };
        Ok(())
    }
}

fn clear_display(sequence: &mut [Node], staves: &BTreeSet<StaffId>) {
    for n in sequence {
        let events = match n {
            Node::Tuplet(t) => {
                clear_display(&mut t.children, staves);
                continue;
            }
            Node::Tremolo(t) => &mut t.events[..],
            Node::Event(e) => std::slice::from_mut(e),
        };
        for e in events {
            for staff in std::iter::once(&mut e.staff).chain(
                e.before
                    .iter_mut()
                    .chain(&mut e.after)
                    .map(|g| &mut g.staff),
            ) {
                if staff.is_some_and(|s| staves.contains(&s)) {
                    *staff = None;
                }
            }
        }
    }
}
