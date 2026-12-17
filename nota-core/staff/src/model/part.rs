//! 跨小节对象（Span）与声部（`PartLayout`）、声部组。

use crate::tick::Fraction;
use nota_projection::base::js;

use super::*;

// ---------------- Span objects（跨小节对象） ----------------

/// `SpanObj` 的公共字段。
#[derive(Clone, Debug, Default)]
pub struct SpanObj {
    pub part: PartId,
    pub start_tick: Fraction,
    pub end_tick: Fraction,
    pub above: bool,
}


/// `SpanOverNotes`：起止两个音。
#[derive(Clone, Debug, Default)]
pub struct SpanNotes {
    pub start_note: Option<NoteId>,
    pub end_note: Option<NoteId>,
}

#[derive(Clone, Debug, Default)]
pub struct Slur {
    pub mark_id: Option<nota_score::MarkId>,
    pub span: SpanObj,
    pub notes: SpanNotes,
    /// 源谱没写朝向：等符干定好后由 `part_guess_tied_placement` 定
    pub auto_dir: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Tied {
    pub mark_id: Option<nota_score::MarkId>,
    pub staff_shift: f64,
    pub numeric_shift: f64,
    pub span: SpanObj,
    pub notes: SpanNotes,
    /// 0 middle, 1 up, -1 below
    pub y_offset_type: f64,
    /// 源谱写了朝向（`<tied orientation|placement>`，只在自动铺排时读）：`above` 照它，`part_guess_tied_placement` 不再猜
    pub src_dir: bool,
}

#[derive(Clone, Debug)]
pub struct Tuplet {
    pub span: SpanObj,
    pub notes: SpanNotes,
    pub actual: u16,
    pub bracket: Option<bool>,
}

impl Default for Tuplet {
    fn default() -> Self {
        Tuplet { span: SpanObj::default(), notes: SpanNotes::default(), actual: 1, bracket: None }
    }
}

impl Tuplet {
    pub fn make_number(t: f64) -> String {
        glyph_digits(gc("tuplet0"), t)
    }
}

/// 混排里房号在简谱层之上占的高度（tenths）：竖脚 20 + 离简谱层 16 + 横线上方余量 4。
/// 混排的房号排在简谱层之上（离简谱层那道空给高音点与简谱连音弧），系统纵向范围同步加这一截，行距随之撑开。
pub const MIXED_ENDING_BAND: f64 = 40.0;

#[derive(Clone, Debug, Default)]
pub struct Ending {
    pub span: SpanObj,
    /// 起始小节
    pub start_measure: MeasId,
    pub end_measure: MeasId,
    pub number: String,
    pub has_stop: bool,
}


/// 跨行指示沿用原谱两端的和弦，断行以后才生成各行实际占据的区间。
#[derive(Clone, Copy, Debug)]
pub struct SpanLine {
    pub mark_id: nota_score::MarkId,
    pub start: ChordId,
    pub end: ChordId,
    pub kind: LineKind,
}

#[derive(Clone, Copy, Debug)]
pub enum LineKind {
    Wedge { crescendo: bool },
    Pedal,
    Octave { above: bool, double: bool },
}

#[derive(Clone, Debug)]
pub struct LineSegment {
    pub mark_id: nota_score::MarkId,
    pub kind: LineKind,
    pub starts: bool,
    pub ends: bool,
    pub glyph: String,
    pub dynamics: [Option<TextId>;2],
    pub ink: nota_projection::base::geom::Rect,
    pub y: f64,
}

/// 琶音线（`arpeggioGroup` 的 x）在和弦墨迹左缘（符头、临时记号取最左）往左这么多（tenths）；
/// 波浪线墨迹在 x 右边 3.9～8.4，离符头约 0.36 格（照八段锦钢片琴原 PDF 量的约 0.3 格）
pub const ARPEGGIO_LEAD: f64 = 12.0;
/// 排版给琶音在和弦左边让出的宽：线的墨迹左缘到和弦墨迹左缘（`pass.rs::entry_reach` 算进槽宽，首音的琶音不压小节线）。
/// 画法与简谱共用 `nota_scene::arpeggio`，画在符头与临时记号左边
pub const ARPEGGIO_RESERVE: f64 = ARPEGGIO_LEAD - 3.9;

/// 琶音（model.hpp:435 Arpeggiate）：同一 offset 上的一组音符。
#[derive(Clone, Debug, Default)]
pub struct Arpeggiate {
    pub notes: Vec<NoteId>,
}

#[derive(Clone, Debug, Default)]
pub struct LrcExtend {
    pub span: SpanObj,
    pub notes: SpanNotes,
    pub start: Option<LyricId>,
    pub stop: Option<LyricId>,
}

// ---------------- Part ----------------

#[derive(Clone, Debug, Default)]
pub struct PartLayout {
    pub pid: String,
    /// 声部名与缩写（`<part-name>` / `<part-abbreviation>`），字号 pt（没给为 0）。只在源谱版面档印
    pub name: String,
    pub abbrev: String,
    pub name_size: f64,
    pub measures: Vec<PmId>,
    pub staves: Vec<PartStaff>,

    pub slurs: Vec<SlurId>,
    pub tied: Vec<TiedId>,
    pub tuplets: Vec<TupletId>,
    pub endings: Vec<EndingId>,
    pub lines: Vec<SpanLine>,
    pub lrc_extends: Vec<LrcExtId>,
}

// ---------------- PartGroup ----------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GroupSymbol {
    #[default]
    None,
    Bracket,
    Brace,
}

impl GroupSymbol {
    /// 谱表左端到括号起笔处的距离，单位为十分之一线距。
    pub(crate) fn inset(&self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Bracket => 10.5,
            Self::Brace => 14.0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PartGroup {
    pub parts: Vec<PartId>,
    pub number: String,
    pub barline: bool,
    pub symbol: GroupSymbol,
    /// 单个多谱表声部的 `<part-symbol top-staff bottom-staff>`：符号只括声部内这几行谱（0 基，含两端）
    pub staff_range: Option<(usize, usize)>,
}

/// `part_guess_tied_placement` 里的端点；`other` 是另一端在表里的下标。
#[derive(Clone, Debug)]
struct ArcPt {
    note: NoteId,
    up: bool,
    has_dir: bool,
    owner: Option<TiedId>,
    other: usize,
}

/// 按 `NoteEntry | null` 分组的端点表（JS `Map` 的插入序）。
type PtMap = Vec<(Option<EntryId>, Vec<usize>)>;

fn pt_push(m: &mut PtMap, k: Option<EntryId>, v: usize) {
    match m.iter_mut().find(|(e, _)| *e == k) {
        Some((_, arr)) => arr.push(v),
        None => m.push((k, vec![v])),
    }
}

fn pt_get(m: &PtMap, k: Option<EntryId>) -> &[usize] {
    m.iter().find(|(e, _)| *e == k).map_or(&[], |(_, v)| v.as_slice())
}

impl<'d> StaffLayout<'d> {
    // ───────── 跨度 ─────────

    pub fn slur_start_chord(&self, s: SlurId) -> ChordId {
        self[self[s].notes.start_note.expect("圆滑线有起音")].chord
    }
    pub fn slur_end_chord(&self, s: SlurId) -> ChordId {
        self[self[s].notes.end_note.expect("圆滑线有止音")].chord
    }
    pub fn tied_start_chord(&self, s: TiedId) -> ChordId {
        self[self[s].notes.start_note.expect("延音线有起音")].chord
    }
    pub fn tied_end_chord(&self, s: TiedId) -> ChordId {
        self[self[s].notes.end_note.expect("延音线有止音")].chord
    }
    pub fn tuplet_start_chord(&self, s: TupletId) -> ChordId {
        self[self[s].notes.start_note.expect("连音有起音")].chord
    }
    pub fn tuplet_end_chord(&self, s: TupletId) -> ChordId {
        self[self[s].notes.end_note.expect("连音有止音")].chord
    }

    /// 五线谱上括号/数字两端的 y（render.cpp::drawTuplet：在符杠一侧贴符尾，在符头一侧离符干端 15，再外推 10）。
    pub fn tuplet_staff_ends(&self, t: TupletId) -> [f64; 2] {
        let above = self[t].span.above;
        let sign = if above { 1.0 } else { -1.0 };
        let end_y = |c: ChordId| {
            (if above == self[c].stem_up { self.chord_tail_y(c, true) - 10.0 * sign } else { self.chord_stem_y(c) - 15.0 * sign }) - sign * 10.0
        };
        [end_y(self.tuplet_start_chord(t)), end_y(self.tuplet_end_chord(t))]
    }

    /// 和弦墨迹左缘（与音符同一坐标）：这组音所在各 entry 的符头与临时记号取最左
    pub fn arpeggiate_ink_left(&self, a: ArpegId, entries: &[EntryId]) -> f64 {
        let mut left = f64::INFINITY;
        for &e in entries {
            let ent = &self[e];
            if !ent.notes.iter().any(|&n| self[n].arpeg == Some(a)) {
                continue;
            }
            for &n in &ent.notes {
                if !self[self[n].chord].rest() {
                    left = js::min(left, self[n].x);
                }
            }
            for acc in &ent.acc.accidentals {
                if let Some(x) = acc.xpos {
                    left = js::min(left, x);
                }
            }
        }
        left
    }

    // ───────── PartLayout ─────────

    /// 没写朝向的弧画在音符上方让开下面的歌词：`StaffLayout.arcsAbove` 的谱，且本声部有歌词。
    /// 没歌词的照常规制谱：延音线与符干反向，圆滑线所跨符干全朝上时在下方。
    pub fn part_arcs_above(&self, p: PartId) -> bool {
        self[p].measures.iter().any(|&md| !self[md].lyrics.is_empty())
    }

    pub fn part_new_measure(&mut self, p: PartId, measure_info: MeasId) -> PmId {
        let id = PmId(self.part_measures.len());
        self.part_measures.push(PartMeasureLayout::new(p, measure_info));
        self[p].measures.push(id);
        id
    }
    fn span_of(p: PartId) -> SpanObj {
        SpanObj { part: p, ..SpanObj::default() }
    }
    pub fn part_new_slur(&mut self, p: PartId) -> SlurId {
        let id = SlurId(self.slurs.len());
        self.slurs.push(Slur { span: Self::span_of(p), ..Slur::default() });
        self[p].slurs.push(id);
        id
    }
    pub fn part_new_tied(&mut self, p: PartId) -> TiedId {
        let id = TiedId(self.tieds.len());
        self.tieds.push(Tied { span: Self::span_of(p), ..Tied::default() });
        self[p].tied.push(id);
        id
    }
    pub fn part_new_tuplet(&mut self, p: PartId) -> TupletId {
        let id = TupletId(self.tuplets.len());
        self.tuplets.push(Tuplet { span: Self::span_of(p), ..Tuplet::default() });
        self[p].tuplets.push(id);
        id
    }
    pub fn part_new_ending(&mut self, p: PartId) -> EndingId {
        let id = EndingId(self.endings.len());
        self.endings.push(Ending { span: Self::span_of(p), ..Ending::default() });
        self[p].endings.push(id);
        id
    }
    pub fn part_new_lrc_extend(&mut self, p: PartId) -> LrcExtId {
        let id = LrcExtId(self.lrc_extends.len());
        self.lrc_extends.push(LrcExtend { span: Self::span_of(p), ..LrcExtend::default() });
        self[p].lrc_extends.push(id);
        id
    }
    /// 新的琶音组（读入处建好再挂到小节上）。
    pub fn new_arpeggiate(&mut self) -> ArpegId {
        let id = ArpegId(self.arpeggiates.len());
        self.arpeggiates.push(Arpeggiate::default());
        id
    }

    pub fn part_set_lyric_font(&mut self, p: PartId, f: &Font) {
        for i in 0..self[p].measures.len() {
            let md = self[p].measures[i];
            for j in 0..self[md].lyrics.len() {
                let l = self[md].lyrics[j];
                self[l].font = f.clone();
            }
        }
    }

    pub fn part_calc_mixed_staff_y(&mut self, p: PartId) {
        for s in 0..self.systems.len() {
            for k in 0..self.systems[s].staves.len() {
                if self.systems[s].staves[k].part_staff.part != p {
                    continue;
                }
                self.sys_staff_calc_mixed_staff_y(SysId(s), k);
            }
        }
    }

    /// 圆滑线起止之间（含两端）同声部的实音符干是否全朝上
    pub fn part_slur_stems_all_up(&self, p: PartId, sl: SlurId) -> bool {
        let a = self.slur_start_chord(sl);
        let b = self.slur_end_chord(sl);
        let t0 = self.chord_tick(a);
        let t1 = self.chord_tick(b);
        for &md in &self[p].measures {
            for &c in &self[md].chords {
                let ch = &self[c];
                if ch.rest() || ch.notes.is_empty() || ch.voice() != self[a].voice() {
                    continue;
                }
                let t = self.chord_tick(c);
                if t.compare_to(&t0) < 0 || t.compare_to(&t1) > 0 {
                    continue;
                }
                if !ch.stem_up {
                    return false;
                }
            }
        }
        self[a].stem_up && self[b].stem_up
    }

    /// Part::guessTiedPlacement（连音线方向推断）。
    pub fn part_guess_tied_placement(&mut self, p: PartId) {
        let arcs_above = self.part_arcs_above(p);

        let slurs = self[p].slurs.clone();
        let tied = self[p].tied.clone();
        for &sl in &slurs {
            if !self[sl].auto_dir {
                continue;
            }
            if arcs_above {
                self[sl].span.above = true;
            } else {
                self[sl].span.above = !self.part_slur_stems_all_up(p, sl);
            }
        }
        let mut pts: Vec<ArcPt> = Vec::new();
        let mut pts_begin: PtMap = Vec::new();
        let mut pts_end: PtMap = Vec::new();

        for &sl in &slurs {
            let above = self[sl].span.above;
            let start_notes = &self[self.slur_start_chord(sl)].notes;
            let end_notes = &self[self.slur_end_chord(sl)].notes;
            let na = if above { start_notes[start_notes.len() - 1] } else { start_notes[0] };
            let nb = if above { end_notes[end_notes.len() - 1] } else { end_notes[0] };
            let ia = pts.len();
            pts.push(ArcPt { note: na, up: above, has_dir: true, owner: None, other: ia + 1 });
            pt_push(&mut pts_begin, self[na].entry, ia);
            pts.push(ArcPt { note: nb, up: above, has_dir: true, owner: None, other: ia });
            pt_push(&mut pts_end, self[nb].entry, ia + 1);
        }
        for &sl in &tied {
            let t = &self[sl];
            let na = t.notes.start_note.expect("延音线有起音");
            let nb = t.notes.end_note.expect("延音线有止音");
            let ia = pts.len();
            pts.push(ArcPt { note: na, up: t.span.above, has_dir: t.src_dir, owner: Some(sl), other: ia + 1 });
            pt_push(&mut pts_begin, self[na].entry, ia);
            pts.push(ArcPt { note: nb, up: t.span.above, has_dir: t.src_dir, owner: Some(sl), other: ia });
            pt_push(&mut pts_end, self[nb].entry, ia + 1);
        }

        let update_dir_by_voice = |sl: &Self, pts: &mut Vec<ArcPt>, m: &PtMap| {
            for (ent, vec) in m {
                let Some(ent) = ent else { continue };
                let mut min_voice = f64::INFINITY;
                let mut max_voice = f64::NEG_INFINITY;
                let mut has_unknown = false;
                for &nt in &sl[*ent].notes {
                    let v = sl[sl[nt].chord].voice();
                    if v > max_voice {
                        max_voice = v;
                    }
                    if v < min_voice {
                        min_voice = v;
                    }
                }
                for &pt in vec {
                    if !pts[pt].has_dir {
                        has_unknown = true;
                    }
                }
                if !has_unknown {
                    continue;
                }
                if min_voice != max_voice {
                    for &pt in vec {
                        if pts[pt].has_dir {
                            continue;
                        }
                        let o = pts[pt].other;
                        pts[pt].has_dir = true;
                        pts[o].has_dir = true;
                        let up = sl[sl[pts[pt].note].chord].voice() == min_voice;
                        pts[pt].up = up;
                        pts[o].up = up;
                    }
                }
            }
        };
        let update_dir_by_pitch = |sl: &Self, pts: &mut Vec<ArcPt>, m: &mut PtMap| {
            for (_, vec) in m.iter_mut() {
                if vec.len() < 2 {
                    continue;
                }
                js::sort_by(vec, |a, b| sl[pts[*a].note].written_pitch - sl[pts[*b].note].written_pitch);
                let mid = vec.len() / 2;
                // 同一个单音上起的弧（圆滑线带着延音线）：没有上下之分，弧朝上的谱都朝上
                let one_note = arcs_above && vec.iter().all(|&pt| pts[pt].note == pts[vec[0]].note);
                for (i, &pt) in vec.iter().enumerate() {
                    if pts[pt].has_dir {
                        continue;
                    }
                    let o = pts[pt].other;
                    pts[pt].has_dir = true;
                    pts[o].has_dir = true;
                    let up = one_note || i >= mid;
                    pts[pt].up = up;
                    pts[o].up = up;
                }
            }
        };
        update_dir_by_voice(self, &mut pts, &pts_begin);
        update_dir_by_voice(self, &mut pts, &pts_end);
        update_dir_by_pitch(self, &mut pts, &mut pts_begin);
        update_dir_by_pitch(self, &mut pts, &mut pts_end);

        let four = Fraction::int(4.0);
        for &sl in &tied {
            let sn = self[sl].notes.start_note.expect("延音线有起音");
            let en = self[sl].notes.end_note.expect("延音线有止音");
            let mut ent = self[sn].entry;
            let mut single_note = ent.map_or(0, |e| self[e].notes.len()) == 1;
            let vec_b = pt_get(&pts_begin, ent);
            if vec_b.len() != 1 {
                continue;
            }
            let pta = vec_b[0];
            ent = self[en].entry;
            if ent.map_or(0, |e| self[e].notes.len()) != 1 {
                single_note = false;
            }
            let vec_e = pt_get(&pts_end, ent);
            if vec_e.len() != 1 {
                continue;
            }
            let ptb = vec_e[0];
            if pts[pta].has_dir {
                self[sl].span.above = pts[pta].up;
            } else {
                let mut ch = self[sn].chord;
                if f_ge(&self[ch].note_type(), &four) {
                    ch = self[en].chord;
                }
                let up = arcs_above || !self[ch].stem_up;
                self[sl].span.above = up;
                pts[pta].up = up;
                pts[ptb].up = up;
                pts[pta].has_dir = true;
                pts[ptb].has_dir = true;
            }

            let sym = self.note_symbol(sn);
            let mif_l = self[self[self.tied_start_chord(sl)].measure].measure_info;
            let mif_r = self[self[self.tied_end_chord(sl)].measure].measure_info;
            let lx = self[sn].x + smufl_width(self.meta, &sym);
            let rx = self[en].x;
            let mut dx = rx - lx;
            if mif_l != mif_r {
                dx += self[mif_l].width;
            }
            if single_note || dx < 20.0 {
                self[sl].y_offset_type = if self[sl].span.above { 1.0 } else { -1.0 };
            }
        }
        for (_, vec) in &pts_end {
            for &pt in vec {
                let Some(owner) = pts[pt].owner else { continue };
                if !pts[pt].has_dir {
                    continue;
                }
                self[owner].span.above = pts[pt].up;
            }
        }
    }
}
