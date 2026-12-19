//! 将原谱的事件、谱表和精确拍位放入五线谱的几何表。
//! 临时索引只记录 ID 对应的几何对象，不复制乐谱树。
mod bars;
mod beams;
mod events;
mod lyrics;
mod points;
mod signatures;
mod spans;

use crate::model::*;
use crate::pass;
use crate::tick::Fraction;
use nota_notation::Notation as Derived;
use nota_scene::scene::smufl::MetaData;
use nota_scene::style::staff::MixedOptions;
use nota_scene::text::MeasureCtx;
use nota_score as ns;
use std::collections::BTreeMap;

#[derive(Default)]
struct Locations {
    measures: BTreeMap<ns::MeasureId, MeasId>,
    parts: BTreeMap<ns::StaffId, PartId>,
    voices: BTreeMap<ns::VoiceId, (PartId, usize)>,
    unresolved: BTreeMap<ns::EventId, Fraction>,
    chords: BTreeMap<ns::EventId, ChordId>,
    notes: BTreeMap<ns::NoteId, NoteId>,
}

impl Locations {
    fn offset(&self, id: ns::EventId, timing: &ns::Timing) -> ns::Result<Fraction> {
        timing.events[&id]
            .start
            .map(Fraction::from_whole)
            .unwrap_or_else(|| {
                self.unresolved
                    .get(&id)
                    .copied()
                    .ok_or_else(|| "缺少事件的显示拍位".into())
            })
    }
}

pub fn layout_score<'d>(
    score: &'d ns::NotaScore,
    timing: &'d ns::Timing,
    notation: &'d Derived<'d>,
    options: MixedOptions,
    meta: &'d MetaData,
    mc: &'d MeasureCtx<'d>,
    mixed: bool,
    pages: &mut crate::pages::PagePlan,
) -> ns::Result<StaffLayout<'d>> {
    let music = score.music()?;
    let index = &notation.index;
    let mut sl = StaffLayout::new(options, score, mixed, meta, mc);
    configure(&mut sl);
    let mut loc = Locations::default();
    let staves = music.ordered_staves()?;
    for staff in &staves {
        let part = sl.new_part();
        loc.parts.insert(staff.id, part);
        if let Some(owner) = music.parts.iter().find(|p| p.staves[0].id == staff.id && !p.name.is_empty()) {
            sl[part].name = owner.name.clone();
        }
        sl[part].pid = format!("P{}", staff.id.0);
        sl[part].staves.push(PartStaff::new(part, 0));
    }
    let name_font = nota_scene::text::Font::new(sl.options.word_font.clone(), 20.);
    let names = sl.parts.iter().filter(|p| !p.name.is_empty())
        .map(|p| name_font.measure_text(mc, &p.name) + 42.).fold(0., f64::max);
    sl.defaults.left_margin += names.min(sl.defaults.page_width * 0.35);
    for (i, voice) in music.voices().enumerate() {
        loc.voices.insert(voice.id, (loc.parts[&voice.staff], i));
    }
    bars::build(&mut sl, &mut loc, music, index, timing, notation)?;
    for (i, staff) in staves.iter().enumerate() {
        let part = PartId(i);
        for mi in 0..sl.measures.len() {
            sl.part_new_measure(part, MeasId(mi));
        }
        signatures::apply(&mut sl, part, staff, music, timing, &loc)?;
    }
    events::place(&mut sl, music, index, timing, notation, &mut loc, &pages.geometry)?;
    points::attach(&mut sl, music, &loc, timing, notation, &pages.geometry)?;
    spans::attach(&mut sl, music, &loc, index);
    lyrics::attach(&mut sl, music, &loc);
    if mixed {
        for chord in &mut sl.chords {
            chord.beat_slots = crate::jprow::beat_slots(chord)?;
        }
    }
    for i in 0..staves.len() {
        let part = PartId(i);
        for md in sl[part].measures.clone() {
            sl.pm_sort_chords(md);
            beams::stems(&mut sl, md);
            sl.pm_layout_notes(md);
            for group in sl[md].beams.clone() {
                sl.beam_refresh(group);
            }
        }
        sl.part_guess_tied_placement(part);
        sl.separate_ties(part);
    }
    let groups = bars::groups(music, &staves, &loc);
    let input = bars::breaks(&sl, music);
    let plan = nota_projection::phrase::LinePlan::new(score.print.lines, music, index, timing);
    pass::finish_mixed_score(&mut sl, &input, groups, &plan, pages)?;
    Ok(sl)
}

fn configure(sl: &mut StaffLayout) {
    sl.defaults.word_font.family = sl.options.word_font.clone();
    sl.defaults.lyric_font.family = sl.options.word_font.clone();
    if let Some(mm) = sl.options.staff_size_mm.filter(|&v| v > 0.) {
        let scale = mm * 72. / 25.4 / 40.;
        let ratio = sl.scaling / scale;
        let d = &mut sl.defaults;
        d.page_width *= ratio;
        d.page_height *= ratio;
        d.top_margin *= ratio;
        d.bottom_margin *= ratio;
        d.left_margin *= ratio;
        d.right_margin *= ratio;
        d.lyric_font.size *= ratio;
        d.word_font.size *= ratio;
        sl.scaling = scale;
    }
    if let Some(pt) = sl.options.lyric_pt.filter(|&v| v > 0.) {
        sl.defaults.lyric_font.size = pt / sl.scaling;
    }
    configure_fonts(sl);
    if let Some(page) = sl.options.page.as_ref() {
        sl.defaults.page_width = page.width_pt / sl.scaling;
        sl.defaults.page_height = page
            .height_pt
            .unwrap_or(page.width_pt * std::f64::consts::SQRT_2)
            / sl.scaling;
        sl.long_image = page.height_pt.is_none();
        if let Some([top, right, bottom, left]) = page.margins_pt.as_deref() {
            sl.defaults.top_margin = top / sl.scaling;
            sl.defaults.right_margin = right / sl.scaling;
            sl.defaults.bottom_margin = bottom / sl.scaling;
            sl.defaults.left_margin = left / sl.scaling;
        }
    }
}

pub(crate) fn apply_font(font: &mut nota_scene::text::Font, spec: &ns::PrintFont, scale: f64) {
    if let Some(family) = &spec.family {
        font.family.clone_from(family);
    }
    if let Some(size) = spec.points() {
        font.size = size / scale;
    }
    font.bold = spec.bold.unwrap_or(font.bold);
    font.italic = spec.italic.unwrap_or(font.italic);
}

fn configure_fonts(sl: &mut StaffLayout) {
    for (role, spec) in &sl.score.print.fonts {
        match role.as_str() {
            "title" | "subtitle" | "credit" => {
                let font = sl.options.header_fonts.entry(role.clone()).or_default();
                font.family.clone_from(&spec.family);
                font.size = spec.points();
                font.bold = spec.bold;
                font.italic = spec.italic;
            }
            "lyric" => apply_font(&mut sl.defaults.lyric_font, spec, sl.scaling),
            "keyMeter" if sl.mixed => apply_font(&mut sl.signature_font, spec, sl.scaling),
            "note" if sl.mixed => {
                let scale = sl.scaling * sl.options.mix_staff_height / 40.;
                apply_font(&mut sl.options.jianpu_font, spec, scale);
            }
            _ => {}
        }
    }
}
