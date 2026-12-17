//! 声部内单小节（`PartMeasureLayout`，dolce::MusicData）与全局小节（`MeasureLayout`，dolce::Measure）。

use std::collections::{BTreeMap, HashMap};

use crate::tick::Fraction;

use super::*;

#[derive(Clone, Debug)]
pub struct ClefMark {
    pub id: nota_score::MarkId,
    pub event: Option<nota_score::EventId>,
    pub signature: ClefSig,
}

#[derive(Clone, Debug)]
pub struct PartMeasureLayout {
    pub measure_info: MeasId,
    pub part: PartId,
    pub chords: Vec<ChordId>,
    /// 换号可以位于没有音符的拍位。按小节内偏移保持可编辑的记号身份。
    pub clefs: BTreeMap<Fraction, ClefMark>,
    pub lyrics: Vec<LyricId>,
    pub harmonies: Vec<HarmId>,
    pub text_blocks: Vec<TextId>,
    pub arpegs: Vec<ArpegId>,
    pub beams: Vec<BeamId>,
    pub grace_beams: Vec<BeamId>,
    pub jp_beams: Vec<BeamId>,
    pub note_entries: Vec<EntryId>,
}

impl PartMeasureLayout {
    pub fn new(part: PartId, measure_info: MeasId) -> PartMeasureLayout {
        PartMeasureLayout {
            measure_info,
            part,
            chords: Vec::new(),
            clefs: BTreeMap::new(),
            lyrics: Vec::new(),
            harmonies: Vec::new(),
            text_blocks: Vec::new(),
            arpegs: Vec::new(),
            beams: Vec::new(),
            grace_beams: Vec::new(),
            jp_beams: Vec::new(),
            note_entries: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EndingType {
    #[default]
    None,
    Start,
    Stop,
    Discontinue,
}

/// 小节线样式（musicpp 用 SMuFL 字形枚举，这里独立枚举；实际用线绘制）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarGlyph {
    Single,
    Double,
    HeavyHeavy,
    Final,
    ReverseFinal,
    /// bar-style none：占位且不可见
    None,
}

#[derive(Clone, Debug, Default)]
pub struct MeasureLayout {
    pub ordinal: usize,
    /// 所在系统：分系统之前为 None
    pub system: Option<SysId>,
    pub number: String,
    /// 多小节休止：这一小节代表几个小节（并过的；0 = 普通小节）。整小节休止画成 H 形横杠加小节数
    pub multi_rest: f64,
    /// 房号（JS `Set` 的插入序）
    pub ending_num: Vec<f64>,
    pub left_ending_type: EndingType,
    pub right_ending_type: EndingType,
    pub index: usize,
    pub dur: Fraction,
    pub(crate) end: Fraction,
    pub offset: Fraction,
    pub width: f64,
    pub forward: bool,
    pub backward: bool,
    pub clef_pos: Option<f64>,
    pub key_pos: Option<f64>,
    pub time_pos: Option<f64>,
    pub key_offest_jp: Option<f64>,
    pub left_barline_pos: f64,
    pub data_pos: f64,
    pub data_end: f64,
    pub show_bar_number: bool,
    /// `<measure implicit="yes">`：不计小节号（小节中间换行拆出的后半、弱起）
    pub implicit: bool,
    pub sib_key_offset: f64,
    pub ent_pos: TickMap<f64>,
    /// 同拍的简谱列共用一个中心，记录相对五线谱拍位左端的偏移量。
    pub mixed_centers: HashMap<Fraction, f64>,
    pub left_barline: Option<BarGlyph>,
    pub right_barline: Option<BarGlyph>,
}

impl MeasureLayout {
    // 不能从教师可编辑的小节号反推折叠前的顺序。
    pub fn source_index(&self) -> usize {
        self.ordinal
    }

    pub fn end_tick(&self) -> Fraction {
        self.end
    }
}

impl<'d> StaffLayout<'d> {
    // ───────── MeasureLayout ─────────

    /// 小节内 tick → x（Measure::getEntPos，相邻插值）。
    pub fn measure_get_ent_pos(&self, m: MeasId, t: &Fraction) -> f64 {
        let me = &self[m];
        let entries = &me.ent_pos.entries;
        let start = me.data_pos.max(10.0);
        let end = me.data_end - self.measures.get(me.index + 1).map_or(0.0, |m| m.sib_key_offset);
        if *t >= me.dur {
            return if me.dur == Fraction::default() { start } else { end };
        }
        let i = entries.partition_point(|e| e.t < *t);
        if let Some(e) = entries.get(i).filter(|e| e.t == *t) {
            return e.v;
        }

        // 首音前的 !skip 和整小节无音符时，以可排版区域两端作虚拟锚点。
        let (a, left) = entries[..i].last().map_or((Fraction::default(), start), |e| (e.t, e.v));
        let (b, right) = entries.get(i).map_or((me.dur, end), |e| (e.t, e.v));
        let ratio = t.distance_from(a) / b.distance_from(a);
        left + (right - left) * ratio
    }

    /// 小节在 system 内的 x 起点（Measure::xpos）。
    pub fn measure_xpos(&self, m: MeasId) -> f64 {
        let sys = self[m].system.expect("小节已分到系统里");
        let mut res = 0.0;
        for &mm in &self[sys].measures {
            if mm == m {
                return res;
            }
            res += self[mm].width;
        }
        res
    }

    // ───────── PartMeasureLayout ─────────

    pub fn pm_new_chord(&mut self, md: PmId, mut chord: ChordLayout<'d>) -> nota_score::Result<ChordId> {
        // 相对小节和相对全谱的拍位需分别约分，任一超限都不能继续排版。
        chord.end_offset = chord.offset.checked_add(chord.dur())?;
        chord.tick = self[self[md].measure_info].offset.checked_add(chord.offset)?;
        chord.end_tick = chord.tick.checked_add(chord.dur())?;
        let id = ChordId(self.chords.len());
        self.chords.push(chord);
        self[md].chords.push(id);
        Ok(id)
    }
    pub fn pm_new_lyric(&mut self, md: PmId, lyric: LyricLayout<'d>) -> LyricId {
        let id = LyricId(self.lyrics.len());
        self.lyrics.push(lyric);
        self[md].lyrics.push(id);
        id
    }
    pub fn pm_new_text(&mut self, md: PmId) -> TextId {
        let id = TextId(self.texts.len());
        self.texts.push(MeasureText::new(md));
        self[md].text_blocks.push(id);
        id
    }

    pub fn pm_system(&self, md: PmId) -> SysId {
        self[self[md].measure_info].system.expect("小节已分到系统里")
    }

    /// 该 part 内 subStaff 的 y 偏移（MusicData::staffY）。
    pub fn pm_staff_y(&self, md: PmId, stf: usize) -> f64 {
        if stf == 0 {
            return 0.0;
        }
        let sys = self.pm_system(md);
        let part = self[md].part;
        let mut res = 0.0;
        for st in &self[sys].staves {
            let ps = st.part_staff;
            if ps.part == part {
                if ps.sub == stf {
                    res += st.distance;
                    break;
                } else if st.staff_visible {
                    res += st.height();
                }
            }
        }
        res
    }

    pub fn pm_xpos(&self, md: PmId) -> f64 {
        self.measure_xpos(self[md].measure_info)
    }

    /// 和弦按起点、和弦内的音按记谱音高排好。
    pub fn pm_sort_chords(&mut self, md: PmId) {
        let mut v = self[md].chords.clone();
        self.sort_by_offset(&mut v);
        self[md].chords = v.clone();
        for c in v {
            self.chord_sort(c);
        }
    }

    /// 复用精确拍位推导的符杠组。不同声部的减时线互不相连。
    pub fn pm_process_jp_beam(&mut self, md: PmId) {
        if !self.mixed { return; }
        let mut layer = self[md].chords.clone();
        layer.sort_by_key(|&c| (self[c].voice_index, self[c].offset));
        let mut last: Option<(_, BeamId)> = None;
        for c in layer {
            let ch = &self[c];
            if ch.jp_beam_count() < 1. || !ch.visible() || ch.placeholder {
                last = None;
                continue;
            }
            let key = (ch.voice_index, ch.beam_group, ch.grace(), ch.after);
            if let Some((prev, id)) = last {
                if prev == key {
                    self[id].chords.push(c);
                    continue;
                }
            }
            let id = self.new_beam(BeamGroup { chords: vec![c], jp: true, double_dir: false });
            self[md].jp_beams.push(id);
            last = Some((key, id));
        }
    }

    /// 同一谱表同一拍位的符头共享附点、加线与变音位置。
    pub fn pm_layout_notes(&mut self, md: PmId) {
        let chords = self[md].chords.clone();
        for &c in &chords {
            self.chord_auto_flip(c);
        }

        let staves = self[self[md].part].staves.len();
        let mut entries: Vec<HashMap<Fraction, EntryId>> = (0..staves).map(|_| HashMap::new()).collect();
        for &c in &chords {
            if self[c].grace() {
                continue;
            }
            let t = self[c].offset;
            for i in 0..self[c].notes.len() {
                let nt = self[c].notes[i];
                // 谱表号越界时 panic
                let sidx = self.note_staff(nt);
                let ent = match entries[sidx].get(&t) {
                    Some(&e) => e,
                    None => {
                        let e = EntryId(self.entries.len());
                        let mut ne = NoteEntry::new(md);
                        ne.sub_staff = sidx;
                        ne.offset = t;
                        self.entries.push(ne);
                        self[md].note_entries.push(e);
                        entries[sidx].insert(t, e);
                        e
                    }
                };
                self[nt].entry = Some(ent);
                self[ent].notes.push(nt);
            }
        }

        self.pm_fix_pitch_for_rest(md);
        for i in 0..self[md].note_entries.len() {
            let e = self[md].note_entries[i];
            self.entry_layout(e, false, 0.0);
        }
    }

    /// 休止符纵向位置（MusicData::fixPitchForRest）。
    pub fn pm_fix_pitch_for_rest(&mut self, md: PmId) {
        for ei in 0..self[md].note_entries.len() {
            let ent = self[md].note_entries[ei];
            let notes = self[ent].notes.clone();
            for &nt in &notes {
                if self[nt].written_pitch >= 0.0 {
                    continue;
                }
                let top = self.note_clef_sig(nt).top_pitch();
                if notes.len() == 1 {
                    self[nt].written_pitch = top - 4.0;
                } else {
                    let mut min_voice = f64::INFINITY;
                    let mut max_voice = f64::NEG_INFINITY;
                    let mut min_pitch = f64::INFINITY;
                    let mut max_pitch = f64::NEG_INFINITY;
                    for &n2 in &notes {
                        let v = self[self[n2].chord].voice();
                        if v < min_voice {
                            min_voice = v;
                        }
                        if v > max_voice {
                            max_voice = v;
                        }
                        let p = self[n2].written_pitch;
                        if p < 0.0 {
                            continue;
                        }
                        if p < min_pitch {
                            min_pitch = p;
                        }
                        if p > max_pitch {
                            max_pitch = p;
                        }
                    }
                    let v = self[self[nt].chord].voice();
                    let mut res: f64;
                    max_pitch += 5.0;
                    min_pitch -= 5.0;
                    if v == min_voice {
                        res = top - 2.0;
                        if res < max_pitch {
                            res = max_pitch;
                        }
                        if (res - top) % 2.0 != 0.0 {
                            res += 1.0;
                        }
                    } else {
                        res = top - 8.0;
                        if res > min_pitch {
                            res = min_pitch;
                        }
                        if (res - top) % 2.0 != 0.0 {
                            res -= 1.0;
                        }
                    }
                    self[nt].written_pitch = res;
                }
            }
        }
    }
}
