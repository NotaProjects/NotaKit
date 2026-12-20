use super::{blocks, boundaries};
use crate::locate::measure_index;
use crate::session::Transaction;
use crate::Selection;
use nota_score::*;
use std::collections::{BTreeMap, BTreeSet};

impl Transaction {
    // 预览和实际续录共用同一套分部、终止线和整小节休止规则。
    pub(crate) fn continue_measure(&mut self, voice: VoiceId) -> Result<()> {
        self.insert_measure(None, Some(voice), false, true)?;
        let music = self.state.score.music_mut()?;
        for (&id, seq) in &mut music.measures.last_mut().unwrap().voices {
            if id != voice {
                seq.push(Node::Event(Event::new(
                    self.ids.alloc(),
                    EventKind::BarRest,
                    None,
                )));
            }
        }
        Ok(())
    }

    pub(crate) fn insert_measure(
        &mut self,
        before: Option<MeasureId>,
        voice: Option<VoiceId>,
        continuous: bool,
        keep_relative: bool,
    ) -> Result<()> {
        let music = self.state.score.music_mut()?;
        let i = before
            .map(|id| measure_index(music, id))
            .transpose()?
            .unwrap_or(music.measures.len());
        let selected = voice
            .or(self.state.selection.voice)
            .or_else(|| music.voices().next().map(|v| v.id))
            .ok_or("请先选择声部")?;
        if !keep_relative {
            blocks::confirm_sources(music, i, true)?;
        }
        blocks::split(music, &mut self.ids, None, i, true)?;
        let mut m = Measure::new(self.ids.alloc());
        m.voices.insert(selected, vec![]);
        if !continuous {
            let left = i.checked_sub(1).and_then(|n| music.measures.get(n));
            let right = music.measures.get(i);
            if let Some(neighbor) = left.or(right) {
                for &v in neighbor.voices.keys() {
                    if right.is_none_or(|r| r.voices.contains_key(&v)) {
                        m.voices.entry(v).or_default();
                    }
                }
            }
        }
        boundaries::split(music, &mut self.ids, i);
        self.state.selection = Selection {
            measure: Some(m.id),
            voice: Some(selected),
            ..Default::default()
        };
        music.measures.insert(i, m);
        Ok(())
    }

    pub(crate) fn delete_measure(
        &mut self,
        id: MeasureId,
        keep_relative: bool,
        cascade: bool,
    ) -> Result<()> {
        let music = self.state.score.music()?;
        let i = measure_index(music, id)?;
        if !keep_relative {
            blocks::confirm_sources(music, i, false)?;
        }
        if i == 0 && music.measures.len() > 1 {
            self.promote_clef()?;
        }
        let music = self.state.score.music_mut()?;
        blocks::split(music, &mut self.ids, None, i, false)?;
        let targets = music
            .marks
            .iter()
            .filter_map(|m| match m.kind {
                MarkKind::Navigation {
                    anchor: Anchor::Start(a) | Anchor::End(a) | Anchor::Fixed(a, _),
                    ..
                } if a == id => Some(m.id),
                _ => None,
            })
            .collect();
        crate::references::remove_marks(music, &targets, cascade)?;
        music.measures.remove(i);
        if i == 0 {
            if let Some(first) = music.measures.first_mut() {
                if let Some(key) = first.key.take() {
                    music.key = key;
                }
                first.cancel = false;
                if let Some(meter) = first.meter.take() {
                    music.meter = meter;
                }
            }
        }
        self.state.selection = Selection {
            measure: music
                .measures
                .get(i)
                .or_else(|| music.measures.last())
                .map(|m| m.id),
            ..Default::default()
        };
        self.join_boundary(i)
    }

    fn promote_clef(&mut self) -> Result<()> {
        let times = timing(&self.state.score)?;
        let music = self.state.score.music_mut()?;
        let first = music.measures[0].id;
        let second = music.measures[1].id;
        let mut changes = BTreeMap::new();
        let mut consumed = BTreeSet::new();
        for mark in &music.marks {
            let MarkKind::Point {
                scope: Scope::Staff(staff),
                anchor,
                name,
                args,
            } = &mark.kind
            else {
                continue;
            };
            if name != "toClef" {
                continue;
            }
            let (m, beat) = match *anchor {
                Anchor::Before(id) => {
                    let at = times.events.get(&id).ok_or("找不到换谱号位置")?;
                    (at.measure, at.start)
                }
                Anchor::Fixed(m, x) => (m, Some(x)),
                Anchor::Start(m) => (m, Some(Fraction::ZERO)),
                _ => continue,
            };
            if m != first && !(m == second && beat == Some(Fraction::ZERO)) {
                continue;
            }
            let rank = (m == second, beat);
            let clef = match args.first().map(String::as_str) {
                Some("treble") => Clef::Treble,
                Some("bass") => Clef::Bass,
                Some("alto") => Clef::Alto,
                Some("tenor") => Clef::Tenor,
                Some("percussion") => Clef::Percussion,
                _ => return Err("找不到换谱号的目标谱号".into()),
            };
            let current = changes.entry(*staff).or_insert((rank, clef));
            if current.0 <= rank {
                *current = (rank, clef);
            }
            consumed.insert(mark.id);
        }
        music.marks.retain(|m| !consumed.contains(&m.id));
        for staff in music.parts.iter_mut().flat_map(|p| &mut p.staves) {
            if let Some(&(_, clef)) = changes.get(&staff.id) {
                staff.clef = clef;
            }
        }
        Ok(())
    }
}
