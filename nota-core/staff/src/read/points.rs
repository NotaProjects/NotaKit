//! 事件附着记号和固定拍位文字。固定拍位可以落在空小节或长音内部。
use super::*;
use nota_notation::symbols;
use nota_scene::articulation::artic_glyph;
use nota_scene::spacing::EQ_PAD_EM;
use nota_scene::text::Font;
use ns::{Anchor, MarkKind, Scope};

pub(super) fn attach(
    sl: &mut StaffLayout,
    m: &ns::Music,
    loc: &Locations,
    time: &ns::Timing,
    derived: &Derived,
    bars: &std::ops::Range<usize>,
) -> ns::Result<()> {
    for mark in &m.marks {
        let (scope, anchor, name, args) = match &mark.kind {
            MarkKind::Point {
                scope,
                anchor,
                name,
                args,
            } => (*scope, *anchor, name.as_str(), args.as_slice()),
            MarkKind::Navigation { anchor, name, .. } => (Scope::Global, *anchor, name.as_str(), &[][..]),
            MarkKind::Finger { note, text } => {
                let Some(&n) = loc.notes.get(note) else {
                    continue;
                };
                let c = sl[n].chord;
                let md = sl[c].measure;
                let mut b = MeasureText::new(md);
                b.mark_id = Some(mark.id.0);
                b.offset = sl[c].offset;
                b.finger = Some((c, *note));
                b.kind = "finger";
                let size = if sl[c].grace() { 12. } else { 15. };
                let font = Font::new(sl.options.word_font.as_str(), size);
                b.add(text, &font, false, None, None);
                store(sl, b);
                continue;
            }
            _ => continue,
        };
        if matches!(name, "toClef" | "breakBeam") {
            continue;
        }
        let (part, mid, tick) = match anchor {
            Anchor::Before(id) | Anchor::After(id) => {
                if let Some(&c) = loc.chords.get(&id) {
                    if notation(sl, c, mark.id, name, args) {
                        continue;
                    }
                }
                let t = &time.events[&id];
                let mut tick = loc.offset(id, time)?;
                if matches!(anchor, Anchor::After(_)) {
                    if let Some(d) = t.length {
                        tick = tick.checked_add(Fraction::from_whole(d)?)?;
                    }
                }
                (loc.parts[&derived.staves[&id]], loc.measures[&t.measure], tick)
            }
            Anchor::Start(id) | Anchor::End(id) | Anchor::Fixed(id, _) => {
                let mid = loc.measures[&id];
                let p = match scope {
                    Scope::Global => PartId(0),
                    Scope::Staff(s) => loc.parts[&s],
                    Scope::Voice(v) => loc.voices[&v].0,
                };
                let tick = match anchor {
                    Anchor::End(_) => sl[mid].dur,
                    Anchor::Fixed(_, f) => Fraction::from_whole(f)?,
                    _ => Fraction::default(),
                };
                (p, mid, tick)
            }
        };
        if !bars.contains(&sl[mid].ordinal) { continue; }
        let md = sl[part].measures[mid.0];
        if name == "space" && matches!(anchor, Anchor::End(_)) {
            let mut ch = ChordLayout::new(md, mark.id.0, None, 0);
            ch.offset = tick;
            ch.placeholder = true;
            let c = sl.pm_new_chord(md, ch)?;
            sl.new_note(c);
        } else {
            text_at(sl, md, tick, mark.id.0, name, args);
        }
    }
    Ok(())
}

fn notation(sl: &mut StaffLayout, c: ChordId, mark: ns::MarkId, name: &str, args: &[String]) -> bool {
    let mut item = NotationItem::new(mark);
    match name {
        "tremolo" => {
            sl[c].tremolo = args.first().and_then(|n| n.parse().ok());
            return true;
        }
        "breath" => {
            sl[c].breath = true;
            return true;
        }
        "arpeggio" => {
            let mut notes = sl[c].notes.clone();
            sl.sort_by_pitch_wr(&mut notes);
            let arp = sl.new_arpeggiate();
            for &n in &notes {
                sl[n].arpeg = Some(arp);
            }
            sl[arp].notes = notes;
            let md = sl[c].measure;
            sl[md].arpegs.push(arp);
            return true;
        }
        "fermata" | "fermataBelow" => {
            item.above = name == "fermata";
            item.symbol = gs(if item.above {
                "fermataAbove"
            } else {
                "fermataBelow"
            });
        }
        "accent" | "marcato" | "staccato" | "staccatissimo" | "tenuto" => {
            item.symbol = artic_glyph(if name == "marcato" { "strong-accent" } else { name }, false);
        }
        "trill" | "mordent" | "invertedMordent" | "turn" | "upBow" | "downBow" => {
            item.outside = true;
            item.symbol = symbols::label(name).unwrap_or_default();
        }
        // 这些记号由独立的局部标注计算墨迹。
        "figures" | "caesura" | "invertedTurn" | "pedal" | "pedalUp" => return true,
        _ => return false,
    }
    sl[c].notations.push(item);
    true
}

fn text_at(sl: &mut StaffLayout, md: PmId, offset: Fraction, id: u32, name: &str, args: &[String]) {
    let mut word = Font::new(sl.options.word_font.as_str(), sl.defaults.word_font.size);
    if let Some(spec) = sl.score.print.fonts.get("expression") {
        super::apply_font(&mut word, spec, sl.scaling);
    }
    let size = word.size;
    let font = Font::new("Bravura", size);
    let mut b = MeasureText::new(md);
    b.mark_id = Some(id);
    b.offset = offset;
    match name {
        "segno" | "coda" => {
            b.kind = if name == "segno" { "segno" } else { "coda" };
            b.x = 15.;
            b.y = 45.;
            let pt = sl.defaults.music_text_font.size / sl.scaling;
            b.add(&gs(name), &font.with_size(0.8 * pt), true, Some(pt), None);
        }
        "tempo" => {
            let Some(bpm) = args.first() else { return };
            b.kind = "metronome";
            let unit = args.get(1).and_then(|s| s.strip_prefix("unit=")).unwrap_or("4");
            let mut symbol = pass::met_note_glyph(match unit.trim_end_matches('.') {
                "1" => "whole",
                "2" => "half",
                "8" => "eighth",
                "16" => "16th",
                "32" => "32nd",
                "64" => "64th",
                "128" => "128th",
                _ => "quarter",
            });
            if unit.ends_with('.') {
                symbol.push_str(&gs("metAugmentationDot"));
            }
            b.add(&symbol, &font, true, None, None);
            let pad = Some(size * EQ_PAD_EM);
            b.add("=", &word, false, None, pad);
            b.add(bpm, &word, false, None, pad);
        }
        "text" | "label" | "chord" | "function" | "roman" | "figures" => {
            let Some(text) = args.first() else { return };
            b.below = name == "figures" || args.get(1).is_some_and(|s| s == "below");
            if name == "figures" {
                b.add(&args.join("\n"), &word, false, None, None)
            } else {
                b.add(text, &word, false, None, None);
            }
        }
        _ if symbols::dynamic(name).is_some() => {
            b.kind = "dynamics";
            let font = font.with_size(16. / sl.scaling);
            b.below = true;
            b.add(
                &nota_scene::dynamics::dynamic_glyphs(name),
                &font,
                true,
                None,
                None,
            );
        }
        _ => {
            let Some(text) = symbols::words(name) else {
                return;
            };
            if matches!(
                name,
                "largo" | "adagio" | "andante" | "moderato" | "allegro" | "presto" | "aTempo" | "tempoI"
            ) {
                b.kind = "tempo-word";
            }
            b.add(text, &word, false, None, None);
        }
    }
    store(sl, b);
}

fn store(sl: &mut StaffLayout, mut b: MeasureText) {
    b.ink = MarkInk::measure(&b, sl);
    let t = sl.pm_new_text(b.measure);
    sl[t] = b;
}
