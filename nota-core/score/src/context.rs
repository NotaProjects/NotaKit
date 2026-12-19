//! 时间按小节顺序和精确拍位比较，参照音按声部的书写顺序索引。
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Deserialize)]
pub enum MusicPosition {
    Before(EventId),
    After(EventId),
    Fixed {
        measure: MeasureId,
        voice: VoiceId,
        beat: Fraction,
    },
}

#[derive(Serialize)]
pub struct ClefChange {
    pub staff: StaffId,
    pub measure: MeasureId,
    pub beat: Fraction,
    pub event: Option<EventId>,
    pub clef: Clef,
}
#[derive(Default, Serialize)]
pub struct Signatures {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<MeasureId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meter: Option<MeasureId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_key: Option<MeasureId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_meter: Option<MeasureId>,
    pub fifths: i8,
    pub clefs: BTreeMap<StaffId, MarkId>,
    pub references: BTreeMap<VoiceId, i16>,
}
#[derive(Default, Serialize)]
pub struct Contexts {
    pub header: Signatures,
    pub bars: BTreeMap<MeasureId, Signatures>,
    pub changes: BTreeMap<MarkId, ClefChange>,
    pub active: BTreeMap<EventId, MarkId>,
    pub after: BTreeMap<EventId, MarkId>,
    pub references: BTreeMap<EventId, i16>,
    pub tops: BTreeMap<StaffId, i16>,
    pub change_tops: BTreeMap<MarkId, i16>,
}
type Place = (usize, Fraction);
#[derive(Serialize)]
pub struct MusicContext<'a> {
    pub measure: MeasureId,
    pub beat: Fraction,
    pub voice: VoiceId,
    pub owner: StaffId,
    pub staff: StaffId,
    pub key: &'a str,
    pub meter: &'a Meter,
    pub clef: Clef,
    pub signatures: &'a Signatures,
    pub change: Option<MarkId>,
    pub reference: Option<i16>,
}
impl MusicContext<'_> {
    pub fn pitch(&self, name: InputName, register: Register) -> Result<Pitch> {
        input_pitch(
            self.key,
            self.clef.top_step(),
            self.reference,
            name,
            register,
        )
    }
}

// 和弦可按任意顺序写入，向上叠音始终参照最高书写音位。
fn highest_step(event: &Event) -> Result<Option<i16>> {
    let mut highest = None;
    for note in event.notes() {
        highest = highest.max(Some(note.pitch.staff_step()?));
    }
    Ok(highest)
}

pub struct ContextIndex<'a> {
    music: &'a Music,
    index: Index<'a>,
    timing: &'a Timing,
    bars: BTreeMap<MeasureId, usize>,
    changes: BTreeMap<StaffId, BTreeMap<Place, MarkId>>,
    prior: BTreeMap<VoiceId, BTreeMap<Place, i16>>,
    pub data: Contexts,
}
impl<'a> ContextIndex<'a> {
    pub fn new(music: &'a Music, timing: &'a Timing) -> Result<Self> {
        let bars = music
            .measures
            .iter()
            .enumerate()
            .map(|(i, m)| (m.id, i))
            .collect();
        let mut this = Self {
            music,
            index: music.index()?,
            timing,
            bars,
            changes: BTreeMap::new(),
            prior: BTreeMap::new(),
            data: Contexts::default(),
        };
        for staff in music.staves() {
            this.data.tops.insert(staff.id, staff.clef.top_step());
        }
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
            let clef = match args.first().map(String::as_str) {
                Some("treble") => Clef::Treble,
                Some("bass") => Clef::Bass,
                Some("alto") => Clef::Alto,
                Some("tenor") => Clef::Tenor,
                Some("percussion") => Clef::Percussion,
                _ => return Err("无效谱号".into()),
            };
            let (measure, beat, event) = match *anchor {
                Anchor::Start(m) => (m, Fraction::ZERO, None),
                Anchor::Fixed(m, f) => (m, f, None),
                Anchor::Before(e) => {
                    let t = this.stamp(e)?;
                    (t.measure, t.start.unwrap_or_default(), Some(e))
                }
                _ => return Err("无效谱号位置".into()),
            };
            let i = *this.bars.get(&measure).ok_or("谱号缺少小节")?;
            this.changes
                .entry(*staff)
                .or_default()
                .insert((i, beat), mark.id);
            this.data.change_tops.insert(mark.id, clef.top_step());
            this.data.changes.insert(
                mark.id,
                ClefChange {
                    staff: *staff,
                    measure,
                    beat,
                    event,
                    clef,
                },
            );
        }
        this.build()?;
        Ok(this)
    }
    fn stamp(&self, id: EventId) -> Result<EventTime> {
        let loc = self.index.event(id)?;
        self.timing
            .events
            .get(&id)
            .or_else(|| self.timing.events.get(&loc.grace?))
            .copied()
            .ok_or_else(|| "缺少事件拍位".into())
    }
    fn active(&self, staff: StaffId, p: Place) -> Option<MarkId> {
        self.changes
            .get(&staff)?
            .range(..=p)
            .next_back()
            .map(|(_, m)| *m)
    }
    fn build(&mut self) -> Result<()> {
        let owners: BTreeMap<_, _> = self.music.voices().map(|v| (v.id, v.staff)).collect();
        let mut events = self.index.sequence.iter().peekable();
        let mut references = BTreeMap::new();
        let (mut key, mut meter) = (None, None);
        self.data.header.fifths = fifths(&self.music.key)?;
        let mut f = self.data.header.fifths;
        for (i, m) in self.music.measures.iter().enumerate() {
            if let Some(k) = &m.key {
                key = Some(m.id);
                f = fifths(k)?;
            }
            if m.meter.is_some() {
                meter = Some(m.id)
            }
            let clefs = self
                .changes
                .keys()
                .filter_map(|&s| Some((s, self.active(s, (i, Fraction::ZERO))?)))
                .collect();
            self.data.bars.insert(
                m.id,
                Signatures {
                    key,
                    meter,
                    fifths: f,
                    clefs,
                    references: references.clone(),
                    ..Default::default()
                },
            );
            while let Some(&&id) = events.peek() {
                let loc = self.index.event(id)?;
                if loc.measure != i {
                    break;
                }
                events.next();
                let stamp = self.stamp(id)?;
                let staff = loc
                    .event
                    .staff
                    .unwrap_or(*owners.get(&loc.voice).ok_or("未知声部")?);
                let beat = stamp.start.unwrap_or_default();
                let before = self.active(staff, (i, beat));
                let after = self.active(
                    staff,
                    (i, beat.checked_add(stamp.length.unwrap_or_default())?),
                );
                if let Some(mark) = before {
                    self.data.active.insert(id, mark);
                }
                if let Some(mark) = after.filter(|_| before != after) {
                    self.data.after.insert(id, mark);
                }
                if let Some(r) = highest_step(loc.event)? {
                    references.insert(loc.voice, r);
                    self.prior
                        .entry(loc.voice)
                        .or_default()
                        .insert((i, beat), r);
                }
                if let Some(&r) = references.get(&loc.voice) {
                    self.data.references.insert(id, r);
                }
            }
        }
        let (mut k, mut t) = (None, None);
        for m in self.music.measures.iter().rev() {
            let s = self.data.bars.get_mut(&m.id).unwrap();
            s.next_key = k;
            s.next_meter = t;
            if m.key.is_some() {
                k = Some(m.id)
            }
            if m.meter.is_some() {
                t = Some(m.id)
            }
        }
        self.data.header.next_key = k;
        self.data.header.next_meter = t;
        Ok(())
    }
    pub fn at(&self, pos: MusicPosition) -> Result<MusicContext<'_>> {
        let (measure, voice, beat, display, id) = match pos {
            MusicPosition::Fixed {
                measure,
                voice,
                beat,
            } => (measure, voice, beat, None, None),
            MusicPosition::Before(id) | MusicPosition::After(id) => {
                let t = self.stamp(id)?;
                let mut beat = t.start.ok_or("未知事件位置")?;
                if matches!(pos, MusicPosition::After(_)) {
                    beat = beat.checked_add(t.length.ok_or("未知事件时值")?)?;
                }
                (
                    t.measure,
                    t.voice,
                    beat,
                    self.index.event(id)?.event.staff,
                    Some(id),
                )
            }
        };
        let owner = self
            .music
            .voices()
            .find(|v| v.id == voice)
            .ok_or("未知声部")?
            .staff;
        let staff = display.unwrap_or(owner);
        let i = *self.bars.get(&measure).ok_or("未知小节")?;
        let signatures = &self.data.bars[&measure];
        let change = self.active(staff, (i, beat));
        let clef = if let Some(c) = change {
            self.data.changes[&c].clef
        } else {
            self.music
                .staves()
                .find(|s| s.id == staff)
                .ok_or("未知谱表")?
                .clef
        };
        let key = signatures
            .key
            .and_then(|m| self.music.measures[self.bars[&m]].key.as_deref())
            .unwrap_or(&self.music.key);
        let meter = signatures
            .meter
            .and_then(|m| self.music.measures[self.bars[&m]].meter.as_ref())
            .unwrap_or(&self.music.meter);
        let reference = match (id, pos) {
            (Some(e), MusicPosition::After(_)) => self.data.references.get(&e).copied(),
            _ => self
                .prior
                .get(&voice)
                .and_then(|p| p.range(..(i, beat)).next_back().map(|(_, r)| *r)),
        };
        Ok(MusicContext {
            measure,
            voice,
            beat,
            owner,
            staff,
            key,
            meter,
            clef,
            signatures,
            change,
            reference,
        })
    }
}
