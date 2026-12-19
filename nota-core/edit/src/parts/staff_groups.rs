use crate::{session::Transaction, Selection};
use nota_score::*;
use std::collections::{BTreeMap, BTreeSet};

impl Transaction {
    pub(crate) fn group_staves(&mut self, staves: Vec<StaffId>, brace: bool) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let parts = DerivedParts::capture(music)?;
        let id = self.ids.alloc();
        music.staff_groups.push(StaffGroup { id, staves, brace });
        music.ordered_staves()?;
        parts.rebuild(music, &mut self.ids)?;
        self.state.selection = Selection {
            group: Some(id),
            ..Default::default()
        };
        Ok(())
    }
}

// 同一范围后来套上的括号在外层，直接父组取最内层。方括号不合并分部。
fn owner(music: &Music, staff: StaffId) -> u32 {
    music
        .staff_groups
        .iter()
        .filter(|g| g.staves.contains(&staff))
        .min_by_key(|g| g.staves.len())
        .filter(|g| g.brace)
        .map_or(staff.0, |g| g.id.0)
}

pub(crate) struct DerivedParts(Vec<StaffId>);

impl DerivedParts {
    // 只按括号重建原本就能由谱表分组推断的分部。命名分部及外部指定的归属保持原样。
    pub(crate) fn capture(music: &Music) -> Result<Self> {
        let mut owners = BTreeSet::new();
        for part in &music.parts {
            let first = owner(music, part.staves[0].id);
            if part.instrument.is_some()
                || !part.name.is_empty()
                || !owners.insert(first)
                || part.staves.iter().any(|s| owner(music, s.id) != first)
            {
                return Ok(Self(vec![]));
            }
        }
        Ok(Self(
            music.ordered_staves()?.into_iter().map(|s| s.id).collect(),
        ))
    }

    pub(crate) fn rebuild(self, music: &mut Music, ids: &mut Ids) -> Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let mut staves = BTreeMap::new();
        let mut voices: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for part in std::mem::take(&mut music.parts) {
            for staff in part.staves {
                staves.insert(staff.id, (part.id, staff));
            }
            for voice in part.voices {
                voices.entry(voice.staff).or_default().push(voice);
            }
        }
        let mut parts = BTreeMap::new();
        let mut used = BTreeSet::new();
        for id in self.0 {
            let Some((original, staff)) = staves.remove(&id) else {
                continue;
            };
            let key = owner(music, id);
            let i = *parts.entry(key).or_insert_with(|| {
                let i = music.parts.len();
                music.parts.push(Part {
                    instrument: None,
                    id: if used.insert(original) {
                        original
                    } else {
                        ids.alloc()
                    },
                    name: String::new(),
                    staves: vec![],
                    voices: vec![],
                });
                i
            });
            music.parts[i].staves.push(staff);
            music.parts[i]
                .voices
                .extend(voices.remove(&id).unwrap_or_default());
        }
        Ok(())
    }
}
