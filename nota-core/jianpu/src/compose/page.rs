//! 一页：谱组、声部、连谱号的绘制。内联层（`paint_layer`）与 `paint_voice` 互相调用，同在本文件。



use nota_scene::dash::{sustain_dash, DashStyle};
use nota_scene::jpnumber::beam_line;
use nota_scene::stack::{beam_y, octave_dot_ys, StackStyle};
use nota_scene::scene::{Identity, IdentityKind, Node, Role};
use nota_scene::text::syllable::syllable_run;
use nota_scene::text::CompressMode;
use nota_projection::view::ast::{LyricLine, MusicElement};

use super::barline::paint_barline;
use super::brace::{brace_item, paint_brace, BraceKind};
use super::ctx::{band_of, digit_item, digit_origin, dot, eid, font, ident, items_key, rect, text, Ctx};
use super::header::paint_header;
use super::lyric::{paint_join_brace, paint_lyric_annotations, paint_syllables};
use super::marks::paint_mark;
use super::note::{paint_band, paint_note};
use crate::model::{PlacedGroup, PlacedItem, PlacedLayer, PlacedMark, PlacedPage, PlacedText, PlacedUnderline, PlacedVoice};
use crate::place::vertical::{note_beams, words_lead};
use crate::util::{max, min};

struct SystemMetrics {
    notes_left: f64,
    brace_x: f64,
    label_left: f64,
}

/// 一组（system）的左缘布局：段号占位 → 细竖线 → 连谱号
fn system_metrics(c: &Ctx, group: &PlacedGroup, page: &PlacedPage) -> SystemMetrics {
    let m = c.m;
    let mc = c.env.mc;
    let label_font = font(&m.style.font.text.family, m.style.size.verse_num, false);
    let width_of = |g: &PlacedGroup| -> f64 {
        let mut w: f64 = 0.0;
        for v in &g.voices {
            for line in &v.voice.line.lyrics {
                if let Some(a) = line.annotation.as_deref().filter(|s| !s.is_empty()) {
                    w = max(w, label_font.measure_text(mc, a));
                }
            }
        }
        w
    };
    let label_width = width_of(group);
    let mut slot_width = label_width;
    for g in &page.groups {
        slot_width = max(slot_width, width_of(g));
    }
    let notes_left = m.page.margin.left;
    let label_to_lyric = m.style.size.verse_num * 0.2;
    let line_to_label = m.style.size.verse_num * 0.55;
    let lyric_font = m.style.font.lyric.at(m.style.size.lyric);
    let mode = CompressMode::parse(&m.style.look.punct_compress);
    let mut lead: f64 = 0.0;
    for v in &group.voices {
        for line in &v.voice.line.lyrics {
            if let Some(syl) = line.syllables.iter().find(|x| !x.text.is_empty()) {
                lead = max(lead, syllable_run(&syl.text, &lyric_font, mc, mode).lead);
            }
        }
    }
    let first_char_half = m.style.size.lyric * 0.5 + lead;
    let label_slot = if slot_width > 0.0 { first_char_half + label_to_lyric + slot_width + line_to_label } else { 0.0 };
    let thin_x = notes_left - max(max(label_slot, m.note.barline_space * 0.55), if lead > 0.0 { first_char_half + label_to_lyric } else { 0.0 });
    let brace_x = thin_x - m.ink.note_height * 0.55;
    let mut label_left = notes_left;
    for v in &group.voices {
        for (verse, line) in v.voice.line.lyrics.iter().enumerate() {
            let Some(ann) = line.annotation.as_deref().filter(|s| !s.is_empty()) else { continue };
            let w = label_font.measure_text(mc, ann);
            let gap = max(line.annotation_gap / 100.0, 0.1) * m.style.size.lyric;
            let first = v.items.iter().find(|it| matches!(it.syllables.get(verse), Some(Some(_))));
            let mut x0 = notes_left - first_char_half;
            if let Some(first) = first {
                let syl = &first.syllables[verse].as_ref().unwrap().syl;
                let s = format!("{}{}", syl.text, syl.trailing_punctuation.as_deref().unwrap_or(""));
                let run = syllable_run(&s, &lyric_font, mc, mode);
                x0 = notes_left + first.x - run.lead - run.body / 2.0;
            }
            label_left = min(label_left, x0 - gap - w);
        }
    }
    SystemMetrics { notes_left, brace_x, label_left }
}

/// 整页的 system 左缘（多声部时是连谱号，单声部时是音符起点 / 段号左缘）
pub fn system_left(c: &Ctx, page: &PlacedPage) -> f64 {
    let mut left = c.m.page.margin.left;
    for group in &page.groups {
        let g = system_metrics(c, group, page);
        left = min(left, if group.has_brace { g.brace_x } else { min(g.notes_left, g.label_left) });
    }
    left
}

pub fn paint_page(c: &mut Ctx, page: &PlacedPage, page_index: usize, prepared: &mut impl Iterator<Item=(Node, f64)>) -> Node {
    let mut root = Node::group();
    if page.first_of_song {
        let sl = system_left(c, page);
        paint_header(c, &mut root, page.song, sl);
    }
    for &(song, dy) in page.headers.iter().flatten() {
        let mut hg = Node::group();
        let sl = system_left(c, page);
        paint_header(c, &mut hg, song, sl);
        hg.shift(0.0, dy);
        root.push(hg);
    }
    for group in &page.groups {
        let (mut sys, text_y) = prepared.next().expect("每个谱组已测量一次");
        // 连谱号随同页最宽段号左移；只有这种组合需要在分页确定后重新定位。
        if group.has_brace && page.groups.iter().any(|g| g.voices.iter().any(|v|
            v.voice.line.lyrics.iter().any(|l| l.annotation.is_some()))) {
            sys = paint_group(c, group, page, page_index);
        } else {
            sys.shift(0., group.text_y - text_y);
        }
        root.push(sys);
    }
    root
}

pub(super) fn paint_group(c: &mut Ctx, group: &PlacedGroup, page: &PlacedPage, page_index: usize) -> Node {
    let m = c.m;
    let env = c.env;
    let mut sys = Node::group();
    sys.add_class("system");
    sys.id = Some(ident(IdentityKind::System));
    if let Some(row) = group.group.voices.first() {
        if let (Some(first), Some(last)) = (row.slots.first(), row.slots.last()) {
            let data = sys.data.get_or_insert_with(Default::default);
            data.insert("firstBar".into(), (first.measure+1).into());
            data.insert("lastBar".into(), (last.measure+1).into());
        }
    }
    let texts = &group.group.texts;
    if !texts.is_empty() {
        let f = crate::grid::expression_font(&m.style);
        for (i, t) in texts.iter().enumerate() {
            sys.push(text(&t.text, m.page.margin.left, group.text_y + i as f64 * words_lead(m), f.clone(), c.ink, env));
        }
    }
    let sm = system_metrics(c, group, page);
    let brace_at = match group.brace_from_x {
        Some(bx) => sm.notes_left + bx - m.ink.note_height * 1.41,
        None => sm.brace_x,
    };
    for voice in &group.voices {
        if let Some(name) = &voice.voice.line.caption {
            let size = m.style.size.note * 0.75;
            let font = m.style.font.text.at(size);
            let width = font.measure_text(env.mc, name);
            let right = (sm.notes_left - m.style.size.note * 2.25).min(sm.label_left - 4.).max(1.);
            let factor = (right / width).min(1.);
            sys.push(text(name, right-width*factor, voice.y+size*factor*0.32, font.with_size(size*factor), c.ink, env));
        }
        paint_voice(c, &mut sys, &VoiceArgs::of(voice), page_index, true);
    }
    for block in group.voices.chunk_by(|a,b| a.voice.bar_group==b.voice.bar_group) {
        let first=&block[0];
        let last = block.iter().rfind(|v| v.voice.local.is_empty()).unwrap_or(first);
        if first.y != last.y {
            paint_brace(c, &mut sys, brace_at, first.y, last.y, first.voice.brace);
        }
        super::barline::paint_row(c, &mut sys, &first.items, first.y, |measure| {
            block.iter().rfind(|v| v.voice.local.is_empty() || v.voice.local.contains(&measure))
                .map_or(0., |v| v.y - first.y)
        });
    }
    sys
}

/// 画一个声部要的那几样（取自 `PlacedVoice`；并排块上行借这套画法时另拼一份）
pub struct VoiceArgs<'b> {
    pub lyrics: &'b [LyricLine],
    pub passes: Option<&'b [f64]>,
    pub slot0: Option<(u32, u32)>,
    pub y: f64,
    pub items: &'b [PlacedItem],
    pub underlines: &'b [PlacedUnderline],
    /// 减时线的 `dy` 一律当 0（并排块上行）
    pub zero_dy: bool,
    pub marks: &'b [PlacedMark],
    pub band: &'b [PlacedText],
    pub lyric_y: &'b [f64],
    pub layers: &'b [PlacedLayer],
}

impl<'b> VoiceArgs<'b> {
    pub fn of(v: &'b PlacedVoice) -> VoiceArgs<'b> {
        VoiceArgs {
            lyrics: &v.voice.line.lyrics,
            passes: v.voice.passes.as_deref(),
            slot0: v.voice.slot0,
            y: v.y,
            items: &v.items,
            underlines: &v.underlines,
            zero_dy: false,
            marks: &v.marks,
            band: &v.band,
            lyric_y: &v.lyric_y,
            layers: &v.layers,
        }
    }
}

pub fn paint_voice(c: &mut Ctx, root: &mut Node, voice: &VoiceArgs, page_index: usize, skip_barlines: bool) {
    let m = c.m;
    let env = c.env;
    let left = m.page.margin.left;
    let baseline = voice.y;
    let key = items_key(voice.items);
    c.band = Some((key, band_of(voice.band)));
    c.band_origin = (left, baseline);
    let mut lyric_right: Vec<f64> = vec![];

    // 画了主数字的音符：(落点 x, 组在 root 里的下标)；减时线按它记两端接哪两个数字
    let mut nums: Vec<(f64, usize)> = vec![];

    for (at, it) in voice.items.iter().enumerate() {
        c.pass = voice.passes.and_then(|p| if it.src_index < 0 { None } else { p.get(it.src_index as usize).copied() });
        c.slot = voice.slot0.filter(|_| it.src_index >= 0).map(|(p, f)| [p, f + it.src_index as u32]);
        let x = left + it.x;
        let base = baseline + it.dy.unwrap_or(0.0);
        match &it.element {
            MusicElement::Barline(_) => {
                if !skip_barlines || it.dy.is_some() {
                    paint_barline(c,root,x,base,it,key,at,0.,0.);
                }
                continue;
            }
            MusicElement::Sustain(_) => {
                let mut line = if c.slide {
                    let (dx, dy, _) = digit_origin(c, "-");
                    digit_item("-", x + dx, base + dy, c.digit_font.clone(), c.ink)
                } else {
                    sustain_dash(x, base, &DashStyle { font: c.digit_font.clone(), color: c.ink }, env)
                };
                if let Some(sid) = it.id {
                    line.id = Some(Identity { id: Some(eid(sid)), pass: c.pass.map(|p| p as u32), ..ident(IdentityKind::Sustain) });
                }
                root.push(line);
                paint_band(c, root, key, at, None, it.id);
                paint_syllables(c, root, it, x, voice.lyric_y, Some(&mut lyric_right));
                continue;
            }
            _ => {}
        }
        if let Some(gi) = paint_note(c, root, it, key, at, x, base) {
            nums.push((it.x, gi));
        }

        paint_syllables(c, root, it, x, voice.lyric_y, Some(&mut lyric_right));
    }
    c.pass = None;
    c.slot = None;
    paint_band(c, root, key, usize::MAX, None, None);

    for u in voice.underlines {
        let dy = if voice.zero_dy { 0.0 } else { u.dy.unwrap_or(0.0) };
        let y = baseline + dy + beam_y(m.ink.note_height / 2.0, u.level, &m.ink.stack);
        let mut b = beam_line(u.level, left + u.x0, left + u.x1, y, m.style.stroke.beam, c.ink);
        let mut under = nums.iter().filter(|n| n.0 >= u.x0 - 0.5 && n.0 <= u.x1 + 0.5).map(|n| n.1 as u32);
        if let (Some(l), Some(Role::BeamLine { ends, .. })) = (under.next(), &mut b.role) {
            *ends = Some([l, under.next_back().unwrap_or(l)]);
        }
        root.push(b);
    }

    super::connectors::paint(c, root, voice.lyrics, voice.items, voice.lyric_y, left);
    paint_lyric_annotations(c, root, voice.lyrics, voice.items, voice.lyric_y, left);
    paint_join_brace(c, root, voice.lyrics, voice.lyric_y, &lyric_right);

    for mk in voice.marks {
        paint_mark(c, root, mk, left, baseline + mk.dy.unwrap_or(0.0));
    }
    for layer in voice.layers {
        paint_layer(c, root, layer, left, baseline, page_index);
    }
}

/// 内联层（小字层、`{dsb}` 并排块）
pub fn paint_layer(c: &mut Ctx, root: &mut Node, layer: &PlacedLayer, left: f64, baseline: f64, page_index: usize) {
    let m = c.m;
    let env = c.env;
    if let Some(split) = &layer.split {
        let args = VoiceArgs {
            lyrics: &split.line.lyrics,
            passes: None,
            slot0: None,
            y: baseline + split.dy,
            items: &layer.items,
            underlines: &layer.underlines,
            zero_dy: true,
            marks: &split.marks,
            band: split.band.as_deref().unwrap_or(&[]),
            lyric_y: &[],
            layers: &[],
        };
        paint_voice(c, root, &args, page_index, false);
        let y0 = baseline + split.brace_top;
        let y1 = baseline + split.brace_bottom;
        if let Some(bx) = split.brace_left_x {
            root.push(brace_item(c.ink, left + bx, y0, y1, -1, BraceKind::Split));
        }
        if let Some(bx) = split.brace_right_x {
            root.push(brace_item(c.ink, left + bx, y0, y1, 1, BraceKind::Split));
        }
        return;
    }
    let y = baseline + layer.y.unwrap_or(-m.ink.note_height);
    let cs = m.style.size.cue;
    let f = font(&m.style.font.text.family, c.digit_font.size * cs, false);
    let st = &m.ink.stack;
    let cue = StackStyle { gap: st.gap * cs, dot_radius: st.dot_radius * cs, beam_width: st.beam_width * cs };
    for it in &layer.items {
        let x = left + it.x;
        match &it.element {
            MusicElement::Barline(_) => {
                root.push(rect(c.ink, x - 0.6, y - 10.0, 1.2, 20.0));
                continue;
            }
            MusicElement::Sustain(_) => {
                root.push(sustain_dash(x, y, &DashStyle { font: f.clone(), color: c.ink }, env));
                continue;
            }
            _ => {}
        }
        let MusicElement::Note(n) = &it.element else { continue };
        if n.hidden {
            continue;
        }
        let ch = n.pitch.to_string();
        let b = f.char_bound(env.mc, &ch);
        root.push(text(&ch, x - (b.left + b.right) / 2.0, y - (b.top + b.bottom) / 2.0, f.clone(), c.ink, env));
        let h = m.ink.note_height * cs;
        for dy in octave_dot_ys(n.octave as f64, -h / 2.0, h / 2.0, note_beams(n), &cue) {
            root.push(dot(c.ink, x, y + dy, cue.dot_radius));
        }
    }
    for u in &layer.underlines {
        root.push(beam_line(u.level, left + u.x0, left + u.x1, y + beam_y((m.ink.note_height * cs) / 2.0, u.level, &cue), cue.beam_width, c.ink));
    }
}
