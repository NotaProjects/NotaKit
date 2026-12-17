//! 横向排列：同一拍位的符号归成一列，列宽按内容定，再做歌词避让与两端对齐，解出每个符号的最终 x。
//! 锚点 x 是数字墨迹中心；占位按数字字面宽算。各符号的附带量按 (第几行, 第几个符号) 下标存。

mod columns;
mod justify;

use columns::{columns_of, fixed_space};
use nota_projection::rhythm::MeasureWidth;

// 线距缩放在布局入口统一应用，简谱内部使用默认线距对应的 pt。
const TENTH: f64 = 1.75 * 72. / 25.4 / 10.;
pub(super) use columns::note_right;
pub use justify::apply_placement;
use justify::{justify, justify_answers};

use nota_scene::barline::{BarlineGlyph, BarlineStyle};
use nota_scene::jpglyph::barline_mark;
use nota_scene::syllable::latin_word_break;
use nota_scene::timesig::time_sig_width;
use nota_projection::base::geom::Rect;
use nota_projection::view::ast::{BarlineElement, Meter, MusicElement};

use crate::barspec::fanqie_barline_spec;
use crate::grid::{barline_span, JianpuGrid};
use crate::ink::Ink;
use crate::model::{LyricRun, PlacedItem};
use crate::place::sectionword::{line_start_index, section_word_lines, section_word_of, section_word_slot, widest_line, ChordSpan};
use crate::util::{max, max_of, min, min_of};

/// 一列：同一拍位（或同一条小节线）上各声部的符号
#[derive(Clone, Debug)]
struct Column {
    /// (第几行, 行内第几个符号)
    members: Vec<(usize, usize)>,
    bar: bool,
    rhythm: f64,
    fixed: f64,
    left: f64,
    right: f64,
    lead: f64,
    want: f64,
    over: f64,
    pad: f64,
}

/// 行中转拍：拍号前后各留的那一格 ÷ 音符字号
pub const TIME_SIG_PAD_EM: f64 = 1.0 / 4.0;

/// 小节线占位（相对锚点）
#[derive(Clone, Copy, Debug)]
pub struct BarBox {
    pub left: f64,
    pub right: f64,
    pub first: f64,
}

fn barline_glyph(el: &BarlineElement, m: &JianpuGrid) -> Option<(BarlineGlyph, nota_scene::barline::BarlineSpec)> {
    let (spec, fin) = fanqie_barline_spec(el)?;
    let (top, bot) = barline_span(m);
    let g = BarlineGlyph::new(
        &spec,
        fin,
        &BarlineStyle { top, bot, light: m.style.stroke.barline, heavy: m.style.stroke.final_barline, gap: None, dot_radius: Some(m.style.dot.repeat), dots: None, color: 0.0 },
    );
    Some((g, spec))
}

fn line_xw(g: &BarlineGlyph, k: usize) -> (f64, f64) {
    let n = &g.items[g.lines[k]];
    (n.x(), n.line_ref().map_or(0.0, |l| l.stroke_width))
}

/// 小节线的占位（相对锚点的左右）与线前那一小格要按的高。隐藏线 None
pub fn barline_box(el: &BarlineElement, m: &JianpuGrid) -> Option<BarBox> {
    let (g, spec) = barline_glyph(el, m)?;
    if g.lines.is_empty() {
        return None;
    }
    let (fx, _) = line_xw(&g, 0);
    let (lx, lw) = line_xw(&g, g.lines.len() - 1);
    let r = m.style.dot.repeat;
    let lo = if spec.repeat_backward { 0.0 } else { fx };
    let hi = if spec.repeat_forward { g.width + 2.0 * r } else { lx + lw };
    let (top, bot) = barline_span(m);
    Some(BarBox { left: g.width / 2.0 - lo, right: hi - g.width / 2.0, first: if spec.repeat_backward { 2.0 * r } else { bot - top } })
}

/// 小节线第一根、最后一根竖线的线心（相对锚点）
pub fn barline_lines(el: &BarlineElement, m: &JianpuGrid) -> Option<(f64, f64)> {
    let (g, _) = barline_glyph(el, m)?;
    if g.lines.is_empty() {
        return None;
    }
    Some((line_xw(&g, 0).0 - g.width / 2.0, line_xw(&g, g.lines.len() - 1).0 - g.width / 2.0))
}

/// 行中转拍的拍号占位（含前后两格）
pub fn meter_advance(meter: &Meter, m: &JianpuGrid) -> f64 {
    let pad = m.style.size.note * TIME_SIG_PAD_EM;
    let h = m.style.vertical.barline_height;
    let w = match meter.label.as_deref() {
        Some("free") => h * 0.56,
        Some(label) => label.len() as f64 * h * 0.42,
        None => time_sig_width(meter.numerator, meter.denominator, h, None, None),
    };
    pad + w + pad
}

/// 多小节休止那道横杠的宽（数字墨迹高的倍数）
pub const MULTI_REST_WIDTH: f64 = 3.2;

/// 参加归列的一行：各声部的主行，外加内联层（并排下行、`{bz}` 伴奏行；`bar_base` = 它从主行第几小节起）
pub struct SpacedLine<'a> {
    pub items: &'a [PlacedItem],
    pub pad: &'a [f64],
    pub bar_base: Option<f64>,
    /// 这一行的字号相对主旋律（`{bz}` 伴奏行是 `size.cue`，其余 1）：占位盒与 pad 按它缩
    pub scale: f64,
}

impl<'a> SpacedLine<'a> {
    /// 主旋律那样的一整行
    pub fn main(items: &'a [PlacedItem], pad: &'a [f64]) -> Self {
        SpacedLine { items, pad, bar_base: None, scale: 1.0 }
    }
}

fn squeezed_cols(cols: &[Column], squeeze: f64) -> Vec<Column> {
    const SQUEEZED_DIGIT: f64 = 0.75;
    let k = 1.0 - (1.0 - SQUEEZED_DIGIT) * squeeze;
    cols.iter().map(|c| if c.bar { c.clone() } else { Column { right: c.right * k, ..c.clone() } }).collect()
}

struct Packed {
    x: Vec<f64>,
    lyric_right: Vec<f64>,
}

struct LyricState {
    cur_x: f64,
    prev_blank: f64,
    prev_latin: Vec<String>,
}

fn pack_columns(cols: &[Column], lines: &[SpacedLine], m: &JianpuGrid, ink: &Ink, squeeze: f64) -> Packed {
    let voices = lines.len();
    // 先收紧节奏间距，只有单小节超宽时才压缩字距。
    let rhythm_scale = (1. - squeeze).max(0.);
    let squeeze = (squeeze - 1.).max(0.);
    let gap = m.style.spacing.lyric_gap * (1.0 - squeeze);
    let mut n_: Vec<f64> = vec![];
    let mut cur = 0.0;
    for (i, c) in cols.iter().enumerate() {
        cur += if i == 0 { max(c.lead, c.over) } else { max(c.lead, c.want) };
        // 先给节奏槽留出自然间距，数字、临时记号和歌词只会把相邻列推远。
        let previous = if i == 0 { 0. } else { cols[i - 1].rhythm };
        let step = (previous + c.rhythm) * 0.5;
        let target = n_.last().copied().unwrap_or(0.) + step * rhythm_scale + c.fixed;
        n_.push(max(cur + c.left, target));
        cur = n_[i] + c.right + c.pad;
    }
    let mut xs: Vec<f64> = vec![];
    let mut lyric_right = vec![f64::NEG_INFINITY; cols.len()];
    let mut state: Vec<LyricState> = (0..voices).map(|_| LyricState { cur_x: 0.0, prev_blank: 0.0, prev_latin: vec![] }).collect();
    let mut offset = 0.0;
    for (ci, c) in cols.iter().enumerate() {
        let mut x = n_[ci] + offset;
        let mut runs: Vec<(usize, Vec<LyricRun>)> = vec![];
        for &(v, i) in &c.members {
            let it = &lines[v].items[i];
            let rs: Vec<LyricRun> = it.syllables.iter().flatten().filter(|s| !s.syl.text.is_empty()).map(|s| ink.lyric(&s.syl)).collect();
            if !rs.is_empty() {
                match runs.iter_mut().find(|(vv, _)| *vv == v) {
                    Some(e) => e.1 = rs,
                    None => runs.push((v, rs)),
                }
            }
        }
        for (v, rs) in &runs {
            let st = &state[*v];
            let room = st.prev_blank + gap + min_of(rs.iter().map(|r| r.head_blank));
            let hang = max(0.0, min(min(min_of(rs.iter().map(|r| r.lead)), room), gap));
            let left_most = min_of(rs.iter().map(|r| -(r.lead + r.body / 2.0))) + hang;
            let word_gap = if rs.iter().enumerate().any(|(k, r)| {
                let prev = st.prev_latin.get(k).or(st.prev_latin.first()).map_or("", String::as_str);
                latin_word_break(prev, &r.text)
            }) {
                ink.lyric_space * (1.0 - squeeze / 2.0)
            } else {
                0.0
            };
            x = max(x, st.cur_x + word_gap - left_most);
        }
        offset = x - n_[ci];
        xs.push(x);
        for (v, rs) in &runs {
            let st = &mut state[*v];
            let right_most = max_of(rs.iter().map(|r| r.width - r.lead - r.body / 2.0));
            let tail = min_of(rs.iter().map(|r| r.tail_blank));
            st.cur_x = x + right_most + gap - tail * squeeze;
            st.prev_blank = tail * (1.0 - squeeze);
            st.prev_latin = rs.iter().map(|r| r.text.clone()).collect();
            lyric_right[ci] = max(lyric_right[ci], x + right_most);
        }
    }
    Packed { x: xs, lyric_right }
}

/// 行右缘：从末列往回，到最后一个带歌词的列为止
fn right_of(cols: &[Column], xs: &[f64], lyric_right: &[f64]) -> f64 {
    let mut r: f64 = 0.0;
    for i in (0..cols.len()).rev() {
        r = max(max(r, xs[i] + cols[i].right), lyric_right[i]);
        if lyric_right[i] > f64::NEG_INFINITY {
            break;
        }
    }
    r
}

struct Ctx<'a> {
    fixed: f64,
    m: &'a JianpuGrid,
    width: f64,
}

impl Ctx<'_> {
    fn extra_of(&self, r: f64) -> (f64, bool) {
        let cap = self.m.style.spacing.max_horizontal_scale * (r - self.fixed).max(0.);
        if self.width - r > cap {
            (cap, true)
        } else {
            (self.width - r, false)
        }
    }
    /// `justified(xs)`：rightOf 读的是当前的 X（与 xs 同值），按它两端对齐 xs
    fn justified(&self, cols: &[Column], r: f64, xs: &mut [f64]) {
        if self.width > r {
            justify(cols, xs, self.extra_of(r).0, self.m.style.look.even_justify.unwrap_or(false));
        }
    }
}

/// 各符号最终的 (x, advance)，与 `lines` / `items` 平行
pub type Placement = Vec<Vec<(f64, f64)>>;

/// 一组各声部的横向排列：归列 → 紧排 → 歌词避让 → 两端对齐。返回 (自然宽, 各符号的 x 与 advance)
pub fn place_columns(lines: &[SpacedLine], m: &JianpuGrid, ink: &Ink, width: f64) -> (f64, Placement) {
    let mut cols = columns_of(lines, m, ink);
    let mut out: Placement = lines.iter().map(|l| vec![(0.0, 0.0); l.items.len()]).collect();
    if cols.is_empty() {
        return (0.0, out);
    }
    let p = pack_columns(&cols, lines, m, ink, 0.0);
    let (mut xs, mut lyric_right) = (p.x, p.lyric_right);
    if right_of(&cols, &xs, &lyric_right) > width {
        let base = cols.clone();
        let at = |q: f64, cols: &mut Vec<Column>, xs: &mut Vec<f64>, lr: &mut Vec<f64>| {
            *cols = squeezed_cols(&base, (q - 1.).max(0.));
            let p = pack_columns(cols, lines, m, ink, q);
            *xs = p.x;
            *lr = p.lyric_right;
        };
        let (mut lo, mut hi) = (0.0, 2.0);
        at(hi, &mut cols, &mut xs, &mut lyric_right);
        if right_of(&cols, &xs, &lyric_right) <= width {
            for _ in 0..8 {
                let mid = (lo + hi) / 2.0;
                at(mid, &mut cols, &mut xs, &mut lyric_right);
                if right_of(&cols, &xs, &lyric_right) > width {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            at(hi, &mut cols, &mut xs, &mut lyric_right);
        }
    }
    let fixed = cols.iter().map(|col| col.members.iter().map(|&(v,i)| {
        fixed_space(&lines[v].items[i], m)
    }).fold(0., f64::max)).sum();
    let cx = Ctx { m, width, fixed };
    let answer = lines.iter().any(|l| l.items.iter().any(|it| it.slot.answer.is_some()));
    let words = SectionWordRoom::new(lines, &cols, m, ink, width);
    words.spread(lines, &cols, &cx, ink, &mut xs, &mut lyric_right);
    BarEndRoom::new(lines, &cols, m, ink).spread(lines, &cols, &cx, ink, &mut xs, &mut lyric_right);
    let right = right_of(&cols, &xs, &lyric_right);
    if width > right {
        let (extra, capped) = if answer { (width-right, false) } else {cx.extra_of(right)};
        if answer {
            justify_answers(&cols, &mut xs, extra);
        } else {
            justify(&cols, &mut xs, extra, m.style.look.even_justify.unwrap_or(false));
        }
        let n = cols.len();
        if !capped && n >= 2 && cols[n - 1].bar && !cols[n - 2].bar {
            let (last, prev) = (&cols[n - 1], &cols[n - 2]);
            let dx = xs[n - 1] - last.left - (xs[n - 2] + prev.right);
            let space = width - (xs[n - 1] + last.right);
            if space > 0.0 {
                xs[n - 1] += max(0.0, min(space, m.style.size.note * 3.0 - dx));
            }
        }
    }
    words.nudge(lines, &cols, m, ink, width, &mut xs);
    for (i, c) in cols.iter().enumerate() {
        for &(v, k) in &c.members {
            out[v][k] = (xs[i], if i + 1 < cols.len() { xs[i + 1] - xs[i] } else { c.right });
        }
    }
    (right, out)
}

fn col_of(cols: &[Column], lines: &[SpacedLine]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = lines.iter().map(|l| vec![0; l.items.len()]).collect();
    for (ci, c) in cols.iter().enumerate() {
        for &(v, i) in &c.members {
            out[v][i] = ci;
        }
    }
    out
}

/// 撑开预演用的和弦墨迹范围：按各自锚点居中、没做横向让位
/// `upper`：取双排和弦的上排
fn preview_chords(items: &[PlacedItem], x_of: &dyn Fn(usize) -> f64, ink: &Ink, upper: bool) -> Vec<ChordSpan> {
    let mut chords = vec![];
    for (i, it) in items.iter().enumerate() {
        let text = match &it.element {
            MusicElement::Note(n) => if upper { n.chord_upper.as_deref() } else { n.chord.as_deref() },
            MusicElement::Sustain(s) => if upper { s.chord_upper.as_deref() } else { s.chord.as_deref() },
            _ => None,
        };
        let Some(text) = text.filter(|t| !t.is_empty()) else { continue };
        let (adv, r) = ink.chord(text);
        let Some(r) = r else { continue };
        let x = x_of(i) - adv / 2.0;
        chords.push(ChordSpan { x0: x + r.left, x1: x + r.right, at: i });
    }
    chords
}

struct Word {
    line: usize,
    i: usize,
    ink: Rect,
    start: bool,
}

/// 段落词要的横向地方（`Line.spreadForSectionWords` / `nudgeForSectionWords`）
struct SectionWordRoom {
    col_of: Vec<Vec<usize>>,
    words: Vec<Word>,
}

impl SectionWordRoom {
    fn new(lines: &[SpacedLine], cols: &[Column], m: &JianpuGrid, ink: &Ink, _width: f64) -> SectionWordRoom {
        let mut r = SectionWordRoom { col_of: vec![], words: vec![] };
        if m.style.size.section_word <= 0.0 {
            return r;
        }
        r.col_of = col_of(cols, lines);
        for (li, l) in lines.iter().enumerate() {
            let start = line_start_index(l.items);
            for (i, it) in l.items.iter().enumerate() {
                let Some(w) = section_word_of(&it.element) else { continue };
                let ls = section_word_lines(w);
                if ls.is_empty() {
                    continue;
                }
                r.words.push(Word { line: li, i, ink: widest_line(&ls, |x| ink.section_word(x).2), start: i as i64 == start });
            }
        }
        r
    }

    fn slot(&self, w: &Word, lines: &[SpacedLine], xs: &[f64], m: &JianpuGrid, ink: &Ink, width: f64) -> nota_scene::sectionword::SectionWordSlot {
        let items = lines[w.line].items;
        let cof = &self.col_of[w.line];
        let x_of = |k: usize| xs[cof[k]];
        section_word_slot(items, w.i, &x_of, &preview_chords(items, &x_of, ink, false), w.ink, m, width).0
    }

    fn spread(&self, lines: &[SpacedLine], cols: &[Column], cx: &Ctx, ink: &Ink, xs: &mut [f64], lyric_right: &mut [f64]) {
        let (m, width) = (cx.m, cx.width);
        let size = m.style.size.section_word;
        for w in &self.words {
            if w.start {
                continue;
            }
            let mut probe = xs.to_vec();
            cx.justified(cols, right_of(cols, xs, lyric_right), &mut probe);
            if !self.slot(w, lines, &probe, m, ink, width).lifted {
                continue;
            }
            let now = self.slot(w, lines, xs, m, ink, width);
            if !now.lifted {
                continue;
            }
            let ca = self.col_of[w.line][w.i];
            let mut cb = ca + 1;
            while cb < cols.len() && !cols[cb].bar {
                cb += 1;
            }
            let steps = (cb - ca) as f64;
            let frac = |k: usize| -> f64 {
                if k <= ca {
                    0.0
                } else if k >= cb {
                    1.0
                } else {
                    (k - ca) as f64 / steps
                }
            };
            let shifted = |s: f64| -> Vec<f64> { xs.iter().enumerate().map(|(k, x)| x + s * frac(k)).collect() };
            let mut hi = now.shortfall * steps + size;
            if self.slot(w, lines, &shifted(hi), m, ink, width).lifted {
                continue;
            }
            let mut lo = 0.0;
            while hi - lo > 0.25 {
                let mid = (lo + hi) / 2.0;
                if self.slot(w, lines, &shifted(mid), m, ink, width).lifted {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            if right_of(cols, xs, lyric_right) + hi > width {
                continue;
            }
            for k in 0..xs.len() {
                let d = hi * frac(k);
                xs[k] += d;
                if lyric_right[k] > f64::NEG_INFINITY {
                    lyric_right[k] += d;
                }
            }
        }
    }

    fn nudge(&self, lines: &[SpacedLine], cols: &[Column], m: &JianpuGrid, ink: &Ink, width: f64, xs: &mut [f64]) {
        let n = cols.len() as f64;
        for w in &self.words {
            if !w.start {
                continue;
            }
            let slot = self.slot(w, lines, xs, m, ink, width);
            if !slot.lifted || slot.shortfall <= 0.0 {
                continue;
            }
            let ca = self.col_of[w.line][w.i];
            let denom = n - 2.0 - ca as f64;
            if denom <= 0.0 {
                continue;
            }
            for (k, x) in xs.iter_mut().enumerate().take(cols.len()).skip(ca + 1) {
                *x += (slot.shortfall * (n - 1.0 - k as f64)) / denom;
            }
        }
    }
}

struct BarMark {
    line: usize,
    bar: usize,
    width: f64,
    bar_right: f64,
}

/// 小节线上的跳转字要的横向地方（`Line.spreadForBarEndMarks`）
struct BarEndRoom {
    col_of: Vec<Vec<usize>>,
    marks: Vec<BarMark>,
    size: f64,
}

impl BarEndRoom {
    fn new(lines: &[SpacedLine], cols: &[Column], m: &JianpuGrid, ink: &Ink) -> BarEndRoom {
        let size = if m.style.size.chord > 0.0 { m.style.size.chord } else { m.style.size.note * 0.6 };
        let mut marks = vec![];
        for (li, l) in lines.iter().enumerate() {
            for (i, it) in l.items.iter().enumerate() {
                let MusicElement::Barline(b) = &it.element else { continue };
                if it.dy.is_some() {
                    continue;
                }
                let texts: Vec<&str> = b.ornaments.iter().filter_map(|o| barline_mark(&o.name).and_then(|bm| bm.0)).filter(|t| !t.is_empty()).collect();
                if texts.is_empty() {
                    continue;
                }
                let mut w = 0.0;
                for t in &texts {
                    let r = ink.text(t, crate::model::InkTextRole::Jump);
                    w += max(r.advance, r.ink.right);
                }
                w += (texts.len() as f64 - 1.0) * size * 0.25;
                marks.push(BarMark { line: li, bar: i, width: w, bar_right: barline_box(b, m).map_or(0.0, |bx| bx.right) });
            }
        }
        BarEndRoom { col_of: col_of(cols, lines), marks, size }
    }

    fn shortfall(&self, k: &BarMark, lines: &[SpacedLine], xs: &[f64], ink: &Ink) -> f64 {
        let items = lines[k.line].items;
        let cof = &self.col_of[k.line];
        let x_of = |i: usize| xs[cof[i]];
        let bar_x = x_of(k.bar);
        let mut right_most = f64::NEG_INFINITY;
        // 双排和弦两排各自横向让位，各算各的
        for upper in [false, true] {
            let mut chords = preview_chords(items, &x_of, ink, upper);
            nota_projection::base::js::sort_by(&mut chords, |a, b| a.x0 - b.x0);
            for i in 1..chords.len() {
                let need = chords[i - 1].x1 + self.size * 0.28 - chords[i].x0;
                if need <= 0.0 {
                    continue;
                }
                let dx = min(need, self.size * 1.2);
                chords[i].x0 += dx;
                chords[i].x1 += dx;
            }
            for c in &chords {
                if x_of(c.at) < bar_x {
                    right_most = max(right_most, c.x1);
                }
            }
        }
        right_most + self.size * 0.35 + k.width - (bar_x + k.bar_right)
    }

    fn spread(&self, lines: &[SpacedLine], cols: &[Column], cx: &Ctx, ink: &Ink, xs: &mut [f64], lyric_right: &mut [f64]) {
        for k in &self.marks {
            let mut probe = xs.to_vec();
            cx.justified(cols, right_of(cols, xs, lyric_right), &mut probe);
            if self.shortfall(k, lines, &probe, ink) <= 0.0 {
                continue;
            }
            let need = self.shortfall(k, lines, xs, ink);
            if need <= 0.0 {
                continue;
            }
            if right_of(cols, xs, lyric_right) + need > cx.width {
                continue;
            }
            let cb = self.col_of[k.line][k.bar];
            let mut ca = cb as i64 - 1;
            while ca > 0 && !cols[ca as usize].members.iter().any(|&(v, i)| matches!(lines[v].items[i].element, MusicElement::Note(_))) {
                ca -= 1;
            }
            let steps = cb as f64 - ca as f64;
            for i in 0..xs.len() {
                let ii = i as i64;
                let d = if ii <= ca {
                    0.0
                } else if i >= cb {
                    need
                } else {
                    (need * (ii - ca) as f64) / steps
                };
                xs[i] += d;
                if d > 0.0 && lyric_right[i] > f64::NEG_INFINITY {
                    lyric_right[i] += d;
                }
            }
        }
    }
}

/// 同一组拍位只归列一次，按小节线读取自然宽和保留完整字形的紧排宽。
pub(super) fn measure_widths(lines: &[SpacedLine], m: &JianpuGrid, ink: &Ink) -> Vec<(usize, MeasureWidth)> {
    let cols = columns_of(lines, m, ink);
    let natural = pack_columns(&cols, lines, m, ink, 0.);
    let tight = pack_columns(&cols, lines, m, ink, 1.);
    let mut bars = Vec::new();
    let mut left = (0., 0.);
    let mut first = None;
    for (k, col) in cols.iter().enumerate() {
        if !col.bar {
            let (v, i) = col.members[0];
            first.get_or_insert(lines[v].items[i].slot.measure);
        } else if let Some(index) = first.take() {
            let right = (natural.x[k] + col.right, tight.x[k] + col.right);
            bars.push((index, MeasureWidth {
                natural: right.0 - left.0,
                minimum: right.1 - left.1,
                ..Default::default()
            }));
            left = right;
        }
    }
    bars
}
