//! Note / Chord（`NotationItem`、`NoteLayout`、`ChordLayout`）。

use crate::tick::Fraction;
use nota_projection::base::js;
use nota_score::{Accidental, Event, EventKind, Note, Notehead};
use nota_notation::WrittenPitch;
use nota_scene::scene::smufl::MetaData;

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamVal {
    Begin,
    Continue,
    End,
    Forward,
    Backward,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NotationItem {
    pub mark_id: nota_score::MarkId,
    /// SMuFL 字形
    pub symbol: String,
    pub x: f64,
    pub ink: nota_projection::base::geom::Rect,
    pub y: f64,
    pub above: bool,
    /// 一律印在谱表上方、谱表之外（波音、颤音、弓法），不随符干翻到下面；`layoutNotations` 摞在符头/符干顶之上
    pub outside: bool,
}

impl NotationItem {
    pub fn new(mark_id:nota_score::MarkId) -> Self {
        NotationItem { mark_id, symbol: String::new(), x: 0., ink: Default::default(), y: 0.0, above: true, outside: false }
    }
}

/// `NotationItem.revertMap`：上 / 下两款字形互换。
const REVERT_PAIRS: [(&str, &str); 6] = [
    ("fermataAbove", "fermataBelow"),
    ("articAccentAbove", "articAccentBelow"),
    ("articStaccatoAbove", "articStaccatoBelow"),
    ("articTenutoAbove", "articTenutoBelow"),
    ("articStaccatissimoAbove", "articStaccatissimoBelow"),
    ("articMarcatoAbove", "articMarcatoBelow"),
];

impl NotationItem {
    /// model.cpp:1096 NotationItem::isFermata
    pub fn is_fermata(&self) -> bool {
        is_glyph(&self.symbol, "fermataBelow") || is_glyph(&self.symbol, "fermataAbove")
    }

    /// model.cpp:1100 NotationItem::setAbove —— 翻转上/下时同时换字形。
    pub fn set_above(&mut self, ab: bool) {
        if self.above == ab {
            return;
        }
        self.above = ab;
        for (a, b) in REVERT_PAIRS {
            if is_glyph(&self.symbol, a) {
                self.symbol = gs(b);
                return;
            }
            if is_glyph(&self.symbol, b) {
                self.symbol = gs(a);
                return;
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct NoteLayout<'d> {
    pub chord: ChordId,
    pub entry: Option<EntryId>,
    pub note: Option<&'d Note>,
    pub pitch: Option<&'d WrittenPitch>,
    /// 谱表上的位置（记谱音高按调式音级计，含移调）。**休止由 `fixPitchForRest` 排到谱表上**，所以它是版面坐标
    pub written_pitch: f64,
    pub flipped: bool,
    /// 所属琶音组
    pub arpeg: Option<ArpegId>,
    pub x: f64,
}

impl<'d> NoteLayout<'d> {
    pub fn new(chord: ChordId) -> NoteLayout<'d> {
        NoteLayout {
            chord,
            entry: None,
            note: None,
            pitch: None,
            written_pitch: -1.0,
            flipped: false,
            arpeg: None,
            x: -1.0,
        }
    }

    pub fn parentheses_acc(&self) -> bool {
        self.note.is_some_and(|n| n.accidental == Accidental::Courtesy)
    }

    pub fn acc(&self) -> String {
        let Some(a) = self.pitch.and_then(|p| p.staff) else { return String::new() };
        accidental_sym(f64::from(a), false)
    }

    pub fn jp_accidental(&self) -> Option<f64> {
        self.pitch?.numeric.map(f64::from)
    }
}

#[derive(Clone, Debug)]
pub struct ChordLayout<'d> {
    pub measure: PmId,
    /// 只有空声部与小节末尾的书写空间没有源事件。
    pub event: Option<&'d Event>,
    pub id: u32,
    pub voice_index: usize,
    pub placeholder: bool,
    pub answer_area: bool,
    pub is_grace: bool,
    pub after: bool,
    pub tremolo: Option<f64>,
    pub tremolo_start: Option<f64>,
    pub tremolo_stop: Option<f64>,
    pub repeat_count: usize,
    pub beam_group: Option<u32>,
    pub length: Option<Fraction>,
    pub offset: Fraction,
    pub(crate) end_offset: Fraction,
    pub(crate) tick: Fraction,
    pub(crate) end_tick: Fraction,
    pub(crate) beat_slots: Vec<Fraction>,
    /// 整小节休止（读到时按那一刻**拍号**折算的小节长判，见 `read.rs::load_measure`；无 `<type>` 的休止也算）
    pub measure_rest: bool,
    pub double_side: bool,
    /// 无符干（全音符）默认 0，与 musicpp 一致；有符干者在 calcStemLen 赋值
    pub stem_len: f64,
    pub stem_up: bool,
    /// 跨谱表符杠时符干延伸量（model.hpp stemExtra / styler.cpp calcSlopeLen）
    pub stem_extra: f64,
    pub notes: Vec<NoteId>,
    /// 符杠逐层状态（照 `<beam>`，整声部没写时由自动符杠补）
    pub beams: Vec<BeamVal>,
    pub notations: Vec<NotationItem>,
    /// 换气记号（`breath-mark`）
    pub breath: bool,
}

impl<'d> ChordLayout<'d> {
    pub fn new(measure: PmId, id: u32, event: Option<&'d Event>, voice_index: usize) -> Self {
        Self {
            measure, id, event, voice_index,
            offset: Fraction::int(0.0),
            length: None,
            end_offset: Fraction::default(),
            tick: Fraction::default(),
            end_tick: Fraction::default(),
            beat_slots: Vec::new(),
            beam_group: None,
            answer_area: event.is_some_and(|e| matches!(e.kind, EventKind::BlankBar | EventKind::Blank)),
            is_grace: false, after: false, placeholder: false,
            tremolo: None, tremolo_start: None, tremolo_stop: None,
            repeat_count: 1,
            measure_rest: event.is_none_or(|e| matches!(e.kind, EventKind::BlankBar | EventKind::BarRest)),
            double_side: false,
            stem_len: 0.0,
            stem_up: true,
            stem_extra: 0.0,
            notes: Vec::new(),
            beams: Vec::new(),
            notations: Vec::new(),
            breath: false,
        }
    }

    pub fn visible(&self) -> bool { self.event.is_some() && !self.answer_area }
    pub fn rest(&self) -> bool {
        self.event.is_none_or(|e| !matches!(e.kind, EventKind::Chord(_) | EventKind::Rhythm))
    }
    pub fn grace(&self) -> bool { self.is_grace }
    pub fn cue(&self) -> bool { false }
    pub fn voice(&self) -> f64 { self.voice_index as f64 }
    pub fn dot(&self) -> f64 {
        self.event.and_then(|e| e.duration).map_or(0., |d| f64::from(d.dots))
    }
    /// 只用于图形计算。未定时值不会参与音乐时长累计。
    pub fn dur(&self) -> Fraction {
        self.length.unwrap_or_default()
    }
    pub fn note_type(&self) -> Fraction {
        let unit = self.event.and_then(|e| e.duration).map_or(1, |d| d.unit);
        Fraction::new(4., f64::from(unit))
    }

    /// 简谱减时线条数（语义层 `jianpuShape`）。
    pub fn jp_beam_count(&self) -> f64 {
        self.event.and_then(|e| e.duration).map_or(0., |d| d.unit.ilog2().saturating_sub(2) as f64)
    }

    pub fn repeat_mark(&self) -> Option<&str> {
        match self.event?.kind {
            EventKind::RepeatBeat => Some("repeatBarSlash"),
            EventKind::RepeatBar => Some(match self.repeat_count {
                2 => "repeat2Bars",
                4 => "repeat4Bars",
                _ => "repeat1Bar",
            }),
            _ => None,
        }
    }

    pub fn sym(&self) -> String {
        if let Some(mark) = self.repeat_mark() { return gs(mark); }
        let nt = self.note_type();
        if self.rest() {
            if self.measure_rest {
                return gs("restWhole");
            }
            if nt == Fraction::new(1., 4.) {
                return gs("rest16th");
            }
            if nt == Fraction::new(1., 2.) {
                return gs("rest8th");
            }
            if nt == Fraction::int(1.0) {
                return gs("restQuarter");
            }
            if nt == Fraction::int(2.0) {
                return gs("restHalf");
            }
            if nt == Fraction::int(4.0) {
                return gs("restWhole");
            }
            if nt == Fraction::new(1., 8.) {
                return gs("rest32nd");
            }
            if nt == Fraction::new(1., 16.) {
                return gs("rest64th");
            }
            if nt == Fraction::new(1., 32.) {
                return gs("rest128th");
            }
            // 认不得的休止类型：按四分休止兜底
            return gs("restQuarter");
        }
        let head = if self.rhythm_only() {
            Notehead::X
        } else {
            self.event.and_then(|e| e.notes().first()).map_or(Notehead::Normal, |n| n.head)
        };
        self.head_symbol(head)
    }

    /// 符尾旗字形（Chord::tailSym），四分及以上无旗返回 ""。
    pub fn tail_sym(&self, up: bool) -> String {
        let nt = self.note_type();
        let one = Fraction::int(1.0);
        if self.rest() || f_ge(&nt, &one) {
            return String::new();
        }
        if nt == Fraction::new(1., 16.) {
            return gs(if up { "flag64thUp" } else { "flag64thDown" });
        }
        if nt == Fraction::new(1., 32.) {
            return gs(if up { "flag128thUp" } else { "flag128thDown" });
        }
        if nt == Fraction::new(1., 8.) {
            return gs(if up { "flag32ndUp" } else { "flag32ndDown" });
        }
        if nt == Fraction::new(1., 4.) {
            return gs(if up { "flag16thUp" } else { "flag16thDown" });
        }
        if nt == Fraction::new(1., 2.) {
            return gs(if up { "flag8thUp" } else { "flag8thDown" });
        }
        String::new()
    }

    pub fn notehead_width(&self, meta: &MetaData) -> f64 {
        smufl_width(meta, &self.sym())
    }

    /// 符干末端那个音（朝上取最高）
    pub fn tail_note(&self) -> NoteId {
        if self.stem_up {
            self.notes[self.notes.len() - 1]
        } else {
            self.notes[0]
        }
    }
    /// 符头侧那个音
    pub fn stem_note(&self) -> NoteId {
        if self.stem_up {
            self.notes[0]
        } else {
            self.notes[self.notes.len() - 1]
        }
    }
}

impl<'d> StaffLayout<'d> {
    // ───────── NoteLayout ─────────

    // 每个实际显示谱表独占一条排版轨道，声部身份另存。
    pub fn note_staff(&self, _n: NoteId) -> usize { 0 }
    pub fn note_size(&self, _n: NoteId) -> f64 { 0. }
    pub fn note_visible(&self, n: NoteId) -> bool { self[self[n].chord].visible() }
    pub fn note_end_tick(&self, n: NoteId) -> Fraction {
        let c = self[n].chord;
        self[c].end_offset
    }
    pub fn note_right_side(&self, n: NoteId) -> bool {
        let res = !self[self[n].chord].stem_up;
        if self[n].flipped {
            !res
        } else {
            res
        }
    }
    pub fn note_part_staff(&self, n: NoteId) -> &PartStaff {
        let pm = self[self[n].chord].measure;
        &self[self[pm].part].staves[self.note_staff(n)]
    }
    pub fn note_clef_sig(&self, n: NoteId) -> ClefSig {
        let t = self.chord_tick(self[n].chord);
        self.note_part_staff(n).get_clef(&t)
    }
    pub fn note_line(&self, n: NoteId) -> f64 {
        let t = self.chord_tick(self[n].chord);
        self[n].written_pitch - self.note_part_staff(n).get_top_pitch(&t)
    }
    pub fn note_cy(&self, n: NoteId) -> f64 {
        -self.note_line(n) * 5.0
    }
    pub fn note_cx(&self, n: NoteId) -> f64 {
        self[n].x + self.head_width(n) / 2.0
    }
    pub fn note_right_x_for_tie(&self, n: NoteId) -> f64 {
        let ch = &self[self[n].chord];
        let mut res = self[n].x + self.head_width(n);
        if ch.dot() != 0.0 {
            res += 3.0 + ch.dot() * 4.0;
        }
        res
    }

    pub fn note_number(&self, n: NoteId) -> String {
        if self[self[n].chord].rhythm_only() { return "X".into(); }
        self[n].pitch.map_or_else(|| "0".into(), |p| p.degree.to_string())
    }
    pub fn note_octave_jp(&self, n: NoteId) -> f64 {
        self[n].pitch.map_or(0., |p| p.octave.into())
    }

    pub fn sort_by_pitch_wr(&self, v: &mut [NoteId]) {
        js::sort_by(v, |a, b| self[*a].written_pitch - self[*b].written_pitch);
    }

    // ───────── ChordLayout ─────────

    pub fn new_note(&mut self, c: ChordId) -> NoteId {
        let id = NoteId(self.notes.len());
        self.notes.push(NoteLayout::new(c));
        self[c].notes.push(id);
        id
    }

    pub fn chord_tick(&self, c: ChordId) -> Fraction {
        self[c].tick
    }

    /// 时值区间是否相交（model.cpp:1825 Chord::overlape）。
    pub fn chord_overlape(&self, a: ChordId, ch: ChordId) -> bool {
        let t0 = self.chord_tick(a);
        let t1 = self[a].end_tick;
        let t2 = self.chord_tick(ch);
        let t3 = self[ch].end_tick;
        if t0.compare_to(&t3) >= 0 {
            return false;
        }
        if t1.compare_to(&t2) <= 0 {
            return false;
        }
        true
    }

    pub fn chord_ent_x(&self, c: ChordId) -> f64 {
        self[self[c].notes[0]].x
    }

    pub fn chord_offset_x_pos(&mut self, c: ChordId, dx: f64) {
        for i in 0..self[c].notes.len() {
            let n = self[c].notes[i];
            self[n].x += dx;
        }
    }

    pub fn chord_sort(&mut self, c: ChordId) {
        let mut v = self[c].notes.clone();
        self.sort_by_pitch_wr(&mut v);
        self[c].notes = v;
    }

    /// 二度音程翻转音符头（Chord::autoFlip）。
    pub fn chord_auto_flip(&mut self, c: ChordId) {
        let mut arr = self[c].notes.clone();
        let mut inc = 1.0;
        if !self[c].stem_up {
            inc = -1.0;
            arr.reverse();
        }
        let mut last_flipped = false;
        let mut last: Option<NoteId> = None;
        for n in arr {
            if self[n].written_pitch <= 0.0 {
                continue;
            }
            let Some(l) = last.filter(|_| !last_flipped) else {
                last = Some(n);
                last_flipped = false;
                continue;
            };
            let diff = self[n].written_pitch - self[l].written_pitch;
            if diff == inc || diff == 0.0 {
                last_flipped = true;
                self[c].double_side = true;
                self[n].flipped = true;
            } else {
                last_flipped = false;
            }
            last = Some(n);
        }
    }

    /// `ChordLayout.sortByOffset`
    pub fn sort_by_offset(&self, arr: &mut [ChordId]) {
        js::sort_by(arr, |a, b| self[*a].offset.compare_to(&self[*b].offset) as f64);
    }
}
