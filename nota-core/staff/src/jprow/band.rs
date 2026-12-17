//! 分行后，仅为本行实际参与的声部分配简谱高度。
use super::{digits, main_row};
use crate::model::{arc_extent, ChordId, Notation, StaffLayout, SysId};

#[derive(Clone, Debug, Default)]
pub struct VoiceBand {
    pub voice: usize,
    /// 以所属五线谱顶线为零点，向下为正。
    pub offset: f64,
    pub top: f64,
    pub bar_top: f64,
}

struct Bounds {
    voice: usize,
    top: f64,
    bottom: f64,
    digit_top: f64,
    pitches: usize,
    chords: usize,
}

impl Bounds {
    fn new(sl: &StaffLayout, voice: usize) -> Self {
        Self {
            voice,
            top: 0.,
            bottom: sl.options.mix_staff_height,
            digit_top: 0.,
            pitches: 0,
            chords: 0,
        }
    }

    fn add(&mut self, sl: &StaffLayout, c: ChordId) {
        let ch = &sl[c];
        if !ch.visible() {
            return;
        }
        if !ch.grace() && !ch.rest() {
            self.pitches += 1;
            self.chords += usize::from(ch.notes.len() > 1);
        }
        let room = sl
            .options
            .annotation_room
            .get(&ch.id)
            .copied()
            .unwrap_or_default();
        for (i, (n, row)) in digits(sl, c).into_iter().enumerate() {
            let beams = if i == 0 { ch.jp_beam_count() } else { 0. };
            let top = row.top(sl, n, true);
            let bottom = row.bottom(sl, n, beams);
            self.top = self.top.min(top - room[0] * 1.8);
            self.bottom = self.bottom.max(bottom + room[1] * 1.8);
            if !ch.grace() {
                self.digit_top = self.digit_top.min(row.top(sl, n, false));
            }
        }
    }

    /// A 保持短线。B 只由本行密集柱式和弦或多声部贯通触发。
    fn place(&self, floor: f64, gap: f64, connected: bool) -> VoiceBand {
        let offset = floor - self.bottom;
        let dense = nota_notation::dense_chords(self.chords, self.pitches);
        let bar_top = if dense || connected {
            (self.digit_top - gap).min(0.)
        } else {
            0.
        };
        VoiceBand {
            voice: self.voice,
            offset,
            top: offset + self.top.min(bar_top),
            bar_top: offset + bar_top,
        }
    }
}

impl StaffLayout<'_> {
    pub fn mixed_bands(&self, s: SysId, k: usize) -> Vec<VoiceBand> {
        let staff = &self[s].staves[k];
        let p = staff.part();
        let mut voices: Vec<Bounds> = Vec::new();
        let mut staff_room = 0_f64;
        for &m in &self[s].measures {
            let Some(&md) = self[p].measures.get(self[m].index) else {
                continue;
            };
            for &c in &self[md].chords {
                let ch = &self[c];
                if ch.placeholder || ch.notes.is_empty() || ch.cue() {
                    continue;
                }
                if let Some(room) = self.options.annotation_room.get(&ch.id) {
                    staff_room = staff_room.max(room[0]);
                }
                let voice = ch.voice_index;
                let index = voices
                    .iter()
                    .position(|v| v.voice == voice)
                    .unwrap_or_else(|| {
                        voices.push(Bounds::new(self, voice));
                        voices.len() - 1
                    });
                voices[index].add(self, c);
            }
        }
        for &t in &self[p].tied {
            if let Some(e) = self.tied_ends(s, t, Some(Notation::JianPu)) {
                let voice = self[self.tied_start_chord(t)].voice_index;
                if let Some(row) = voices.iter_mut().find(|v| v.voice == voice) {
                    row.top = row.top.min(arc_extent(&e)[0]);
                }
            }
        }
        for &t in &self[p].slurs {
            if let Some(e) = self.slur_ends(s, t, Some(Notation::JianPu)) {
                let voice = self[self.slur_start_chord(t)].voice_index;
                if let Some(row) = voices.iter_mut().find(|v| v.voice == voice) {
                    row.top = row.top.min(arc_extent(&e)[0]);
                }
            }
        }
        let row = main_row(self);
        voices.sort_by_key(|v| v.voice);
        let connected = voices.len() > 1;
        let mut floor = staff.min_y - self.options.mix_staff_dist - staff_room;
        let mut bands = Vec::with_capacity(voices.len());
        for voice in voices.iter().rev() {
            let band = voice.place(floor, row.st.gap, connected);
            floor = band.top - row.st.gap * 3.;
            bands.push(band);
        }
        bands.reverse();
        bands
    }
}
