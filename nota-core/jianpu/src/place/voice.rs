//! 一行一个声部的符号序列：占位符号、拍位与拍组、减时线分段、歌词音节挂到跟词的符号上。

use std::collections::HashSet;

use nota_scene::accidental::ACCIDENTAL_CLEARANCE;
use nota_scene::beatgroup::{beat_group_index, beat_group_size, pickup_offset};
use nota_scene::grace::grace_advance;
use nota_projection::view::ast::{BarlineType, LyricLine, Meter, MusicElement, ScoreLine};

use crate::grid::{jianpu_grace_metrics, jianpu_grace_notes, JianpuGrid};
use crate::model::{PlacedItem, PlacedUnderline, Syl};
use crate::place::vertical::accidental_lead_of;
use crate::util::max;

/// 并排块右花括号的字形宽（`BRACE_GLYPHS.splitRight.box[2]`）
pub const SPLIT_BRACE_W: f64 = 9.61;

/// 音符/增时线的时值（拍）
pub fn element_beats(el: &MusicElement) -> f64 {
    match el {
        MusicElement::Note(n) => 4. / n.duration as f64 * (2. - 0.5_f64.powi(n.dots as i32)),
        MusicElement::Sustain(s) => 4. / s.duration as f64,
        _ => 0.,
    }
}

fn is_beamed(el: &MusicElement) -> bool {
    matches!(el, MusicElement::Note(n) if n.duration > 4)
}

pub fn takes_lyric(el: &MusicElement) -> bool {
    match el {
        MusicElement::Note(n) => n.lyric_anchor,
        MusicElement::Sustain(s) => s.lyric_anchor,
        _ => false,
    }
}

/// 把一行歌词的音节按顺序发给该行「跟词」的符号。`owners` 与 `lyrics` 平行（各音节的归属音 id）
pub fn assign_lyrics(items: &mut [PlacedItem], lyrics: &[LyricLine], owners: &[Vec<Option<i64>>]) {
    for (verse, line) in lyrics.iter().enumerate() {
        let mut cursor = 0usize;
        for item in items.iter_mut() {
            if !takes_lyric(&item.element) {
                continue;
            }
            let k = cursor;
            cursor += 1;
            let syl = line.syllables.get(k).filter(|s| !s.text.is_empty()).map(|s| Syl {
                syl: s.clone(),
                owner: owners.get(verse).and_then(|o| o.get(k).copied().flatten()),
            });
            if item.syllables.len() <= verse {
                item.syllables.resize(verse + 1, None);
            }
            item.syllables[verse] = syl;
        }
    }
}

/// 一行的拍组上下文
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BeatCtx {
    pub meter: Option<Meter>,
    pub carry_in: Option<f64>,
    pub song_start: bool,
    pub song_end: bool,
}

/// `layoutVoiceLine` 的结果
pub struct VoiceLine {
    pub items: Vec<PlacedItem>,
    pub width: f64,
    pub groups: Vec<f64>,
    pub tail: f64,
    pub pad: Vec<f64>,
}

struct Flat<'a> {
    el: &'a MusicElement,
    src: i64,
}

/// 一行一个声部的符号序列、拍位与拍组。`ids` 与 `voice.elements` 平行（缺的当没有 id）
pub fn layout_voice_line(voice: &ScoreLine, ids: &[Option<i64>], slots: &[crate::view::Slot], m: &JianpuGrid, ctx: &BeatCtx) -> VoiceLine {
    let els = &voice.elements;
    let flat: Vec<_> = els.iter().enumerate()
        .filter(|(_, el)| matches!(el, MusicElement::Note(_) | MusicElement::Sustain(_) | MusicElement::Barline(_)))
        .map(|(i, el)| Flat { el, src: i as i64 })
        .collect();
    // `{dsb}` 并排块的花括号让位
    let mut split_at: Vec<i64> = vec![];
    let mut split_end: HashSet<usize> = HashSet::new();
    for (i, el) in els.iter().enumerate() {
        let MusicElement::InlineLayer(l) = el else { continue };
        if l.role != nota_projection::view::ast::LayerRole::Voice {
            continue;
        }
        split_at.push(i as i64);
        let total: f64 = l.elements.iter().map(element_beats).sum();
        let Some(mut at) = flat.iter().position(|f| f.src > i as i64) else { continue };
        let mut acc = 0.0;
        while at < flat.len() {
            acc += element_beats(flat[at].el);
            if acc >= total - 1e-6 {
                break;
            }
            at += 1;
        }
        let mut after = at;
        while after + 1 < flat.len() && matches!(flat[after + 1].el, MusicElement::Barline(_)) {
            after += 1;
        }
        if after + 1 < flat.len() {
            split_end.insert(at);
        }
    }
    let mut items: Vec<PlacedItem> = vec![];
    let mut beat = 0.0;
    for (i, f) in flat.iter().enumerate() {
        let slot = slots.get(f.src as usize).copied().unwrap_or_else(||crate::view::Slot{
            measure: slots.first().map_or(0,|s|s.measure), ..Default::default()
        });
        let beats=slot.length.map_or_else(|| element_beats(f.el), |q|q.as_f64()*4.);
        if let Some(p)=slot.start { beat=p.as_f64()*4.; }
        items.push(PlacedItem {
            slot,
            index: i,
            src_index: f.src,
            x: 0.0,
            advance: 0.0,
            element: f.el.clone(),
            id: ids.get(f.src as usize).copied().flatten(),
            beat,
            beats,
            syllables: vec![],
            dy: None,
            no_barline: false,
        });
        if matches!(f.el, MusicElement::Barline(_)) {
            beat = 0.0;
        } else {
            beat += beats;
        }
    }
    let (groups, tail) = beat_groups(&items, ctx);
    let mut pad = vec![0.0; flat.len()];
    let mut x = 0.0;
    let gm = jianpu_grace_metrics(m);
    for i in 0..flat.len() {
        let el = flat[i].el;
        let src_index = items[i].src_index;
        items[i].x = x;
        let next = flat.get(i + 1).map(|f| f.el);
        let mut advance = match next {
            None => {
                if matches!(el, MusicElement::Barline(_)) {
                    0.0
                } else {
                    m.note.note_step
                }
            }
            Some(n) if matches!(el, MusicElement::Barline(_)) || matches!(n, MusicElement::Barline(_)) => m.note.barline_space,
            Some(n) => {
                if is_beamed(el) && is_beamed(n) && groups[i] == groups[i + 1] {
                    m.note.beamed_note_step
                } else {
                    m.note.note_step
                }
            }
        };
        if let MusicElement::Note(n) = el {
            advance += m.note.aug_dot_step * n.dots as f64;
        }
        if let MusicElement::Barline(b) = el {
            if b.ornaments.iter().any(|o| o.name == "sbf") {
                pad[i] += m.ink.note_height * 1.5;
            }
        }
        let next_lead = match next {
            Some(MusicElement::Note(n)) => accidental_lead_of(n, m),
            _ => 0.0,
        };
        if next_lead > 0.0 {
            advance += next_lead + m.ink.note_height * ACCIDENTAL_CLEARANCE;
        }
        if let Some(MusicElement::Note(n)) = next {
            if !n.grace_before.is_empty() {
                advance += grace_advance(&jianpu_grace_notes(&n.grace_before), &gm);
            }
        }
        if let MusicElement::Note(n) = el {
            if !n.grace_after.is_empty() {
                advance += grace_advance(&jianpu_grace_notes(&n.grace_after), &gm);
            }
        }
        if split_end.contains(&i) {
            pad[i] += SPLIT_BRACE_W + m.ink.note_height * 0.95;
        }
        if next.is_some() {
            let next_at = flat[i + 1].src;
            for &at in &split_at {
                if at > src_index && at < next_at {
                    pad[i] += SPLIT_BRACE_W + m.ink.note_height * 0.95;
                    break;
                }
            }
        }
        advance += pad[i];
        items[i].advance = advance;
        x += advance;
    }
    VoiceLine { items, width: x, groups, tail, pad }
}

struct Seg {
    from: usize,
    to: usize,
    meter: Option<Meter>,
    carried: bool,
}

/// 谱面拍组（`beatGroups`）
fn beat_groups(items: &[PlacedItem], ctx: &BeatCtx) -> (Vec<f64>, f64) {
    let mut segs: Vec<Seg> = vec![];
    let mut cur = ctx.meter.clone();
    let mut from = 0;
    let carry_in = ctx.carry_in.unwrap_or(0.0);
    let mut carried = carry_in > 0.0;
    for (i, it) in items.iter().enumerate() {
        let MusicElement::Barline(b) = &it.element else { continue };
        segs.push(Seg { from, to: i, meter: cur.clone(), carried });
        if let Some(tm) = &b.temporary_meter {
            cur = Some(tm.clone());
        }
        carried = b.kind == BarlineType::Hidden;
        from = i + 1;
    }
    segs.push(Seg { from, to: items.len(), meter: cur, carried });
    let dur_of = |s: &Seg| -> f64 {
        let mut d = 0.0;
        for it in &items[s.from..s.to] {
            d += it.beats;
        }
        d
    };
    let mut last_filled: i64 = -1;
    for (si, s) in segs.iter().enumerate() {
        if s.to > s.from {
            last_filled = si as i64;
        }
    }
    let mut out = vec![0.0; items.len()];
    let mut tail = 0.0;
    let n = segs.len();
    for (si, seg) in segs.iter().enumerate() {
        let size = seg.meter.as_ref().map_or(1.0, |mt| beat_group_size(mt.numerator, mt.denominator));
        let mut offset = if seg.carried { carry_in } else { 0.0 };
        let open_tail = si == n - 1 && !(si == 0 && ctx.song_start);
        if !seg.carried && !open_tail {
            if let Some(mt) = &seg.meter {
                let next = segs.get(si + 1);
                let skip = pickup_offset((mt.numerator * 4.0) / mt.denominator, dur_of(seg), ctx.song_end && si as i64 == last_filled, next.map(dur_of));
                if skip > 0.0 {
                    offset = skip;
                }
            }
        }
        for i in seg.from..seg.to {
            out[i] = beat_group_index(items[i].beat, offset, size);
        }
        if si == n - 1 && seg.to > seg.from {
            tail = offset + dur_of(seg);
        }
    }
    (out, tail)
}

/// 同一拍组内连续的减时线音符连成一条线，跨组断开（`~`/`^` 可强制连断）
pub fn compute_underlines(voice: &ScoreLine, items: &[PlacedItem], m: &JianpuGrid, group_at: &[f64]) -> Vec<PlacedUnderline> {
    let mut force_join: HashSet<i64> = HashSet::new();
    let mut force_split: HashSet<i64> = HashSet::new();
    let mut seen: i64 = if items.first().is_some_and(|it| it.src_index == -1) { 1 } else { 0 };
    for el in &voice.elements {
        match el {
            MusicElement::Note(_) | MusicElement::Sustain(_) | MusicElement::Barline(_) => seen += 1,
            MusicElement::BeatBoundary(b) => {
                if b.behavior == nota_projection::view::ast::Behavior::Join {
                    force_join.insert(seen - 1);
                } else {
                    force_split.insert(seen - 1);
                }
            }
            _ => {}
        }
    }
    let level_of = |it: &PlacedItem| -> f64 {
        match &it.element {
            MusicElement::Note(n) if !n.hidden => max(0.0, (n.duration as f64 / 4.0).log2()),
            _ => 0.0,
        }
    };
    let mut out = vec![];
    let max_level = items.iter().map(level_of).fold(0.0, max);
    let mut level = 1.0;
    while level <= max_level {
        let mut run: Option<(usize, usize)> = None;
        let flush = |run: &mut Option<(usize, usize)>, out: &mut Vec<PlacedUnderline>| {
            if let Some((a, b)) = run.take() {
                out.push(PlacedUnderline { level, x0: items[a].x - m.note.beam_half_span, x1: items[b].x + m.note.beam_half_span, dy: None });
            }
        };
        for (i, it) in items.iter().enumerate() {
            if level_of(it) < level {
                flush(&mut run, &mut out);
                continue;
            }
            let ii = i as i64;
            let group = |i: usize| items[i].id.and_then(|id| m.overrides.beams.get(&(id as u32))).copied();
            let breaks = i == 0 || force_split.contains(&(ii - 1)) || match (group(i - 1), group(i)) {
                (_, Some(0.)) => true,
                (None | Some(0.), None) => !force_join.contains(&(ii - 1)) && group_at[i - 1] != group_at[i],
                (a, b) => a != b,
            };
            if run.is_some() && breaks {
                flush(&mut run, &mut out);
            }
            run = Some(match run {
                None => (i, i),
                Some((a, _)) => (a, i),
            });
        }
        flush(&mut run, &mut out);
        level += 1.0;
    }
    out
}
