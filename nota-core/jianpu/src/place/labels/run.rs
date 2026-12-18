//! 将同拍的速度术语和节拍器组合成一行。每个片段仍由自己的记号 ID 唯一定位。
use crate::{
    grid::JianpuGrid,
    ink::Ink,
    model::{Face, InkTextRole, PlacedText, TextKind},
    notation::Label,
};
use nota_notation::symbols;
use nota_scene::glyph;

fn parts(label: &Label, m: &JianpuGrid, ink: &Ink) -> Vec<(String, Face, f64)> {
    let text = ink.term.size;
    let name = label.name.as_str();
    if name == "tempo" {
        let unit = label
            .args
            .get(1)
            .and_then(|s| s.strip_prefix("unit="))
            .unwrap_or("4");
        let note = match unit.trim_end_matches('.') {
            "1" => "metNoteWhole",
            "2" => "metNoteHalfUp",
            "8" => "metNote8thUp",
            "16" => "metNote16thUp",
            "32" => "metNote32ndUp",
            _ => "metNoteQuarterUp",
        };
        let mut chunks = vec![(glyph(note), Face::Music, text)];
        if unit.ends_with('.') {
            chunks.push((glyph("metAugmentationDot"), Face::Music, text));
        }
        if let Some(speed) = label.args.first() {
            chunks.push((format!("= {speed}"), Face::Text, text));
        }
        return chunks;
    }
    if matches!(name, "segno" | "coda") {
        return vec![(glyph(name), Face::Music, m.style.size.note * 0.95)];
    }
    let words = match name {
        "barNumber" | "text" | "roman" | "function" | "label" | "chord" => label.args.first().cloned(),
        _ => symbols::words(name).map(str::to_string),
    };
    words.into_iter().map(|s| (s, Face::Text, text)).collect()
}

pub(super) fn runs<'a>(row: &'a [Label], m: &JianpuGrid, ink: &Ink, width: f64) -> Vec<Run<'a>> {
    let mut runs: Vec<Run> = vec![];
    for label in row {
        let mut run = Run {
            label,
            texts: vec![],
            width: 0.,
            top: 0.,
            bottom: 0.,
        };
        for (text, face, size) in parts(label, m, ink) {
            let rect = if label.name == "barNumber" {
                crate::grid::number_font(&m.style).char_bound(ink.env.mc, &text)
            } else if face == Face::Music {
                ink.smufl(&text, size)
            } else {
                ink.text(&text, InkTextRole::Term).ink
            };
            let x = run.width - rect.left;
            run.width = x + rect.right + size * 0.12;
            run.top = run.top.min(rect.top);
            run.bottom = run.bottom.max(rect.bottom);
            run.texts.push(PlacedText {
                mark_id: (label.name != "barNumber").then_some(label.id),
                kind: if label.name == "barNumber" {TextKind::BarNumber} else {TextKind::Direction},
                at: usize::MAX,
                text,
                face,
                size,
                x,
                y: 0.,
                ink: rect.offset(x, 0.),
                xs: None,
                boxed: false,
                bold: false,
            });
        }
        if run.texts.is_empty() {
            continue;
        }
        if let Some(prev) = runs.last_mut() {
            let gap = m.ink.note_height * 0.4;
            if prev.label.measure == label.measure
                && prev.label.at == label.at
                && prev.label.below == label.below
                && prev.width + gap + run.width <= width
                && ((term(prev.label) && label.name == "tempo")
                    || (term(label) && prev.label.name == "tempo"))
            {
                for t in &mut run.texts {
                    t.x += prev.width + gap;
                    t.ink = t.ink.offset(prev.width + gap, 0.);
                }
                prev.texts.extend(run.texts);
                prev.width += gap + run.width;
                prev.top = prev.top.min(run.top);
                prev.bottom = prev.bottom.max(run.bottom);
                continue;
            }
        }
        runs.push(run);
    }
    runs
}

fn term(label: &Label) -> bool {
    matches!(
        label.name.as_str(),
        "largo" | "adagio" | "andante" | "moderato" | "allegro" | "presto"
    )
}

pub(super) struct Run<'a> {
    pub label: &'a Label,
    pub texts: Vec<PlacedText>,
    pub width: f64,
    pub top: f64,
    pub bottom: f64,
}
