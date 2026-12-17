use nota_scene::style::jianpustyle::{FaceSpec, JianpuStyle};
use nota_score::{Print, PrintFont};

fn apply(face: &mut FaceSpec, font: &PrintFont) {
    if let Some(family) = &font.family {
        face.family.clone_from(family);
    }
    face.bold = font.bold.unwrap_or(face.bold);
    face.italic = font.italic.unwrap_or(face.italic);
}

/// 用排版前的字形量宽，明确指定的 pt 字号不随谱面线距变化。
pub(super) fn jianpu(print: &Print, style: &mut JianpuStyle, scale: f64) {
    let original_note = FaceSpec {
        bold: style.look.note_bold,
        ..style.font.note.clone()
    };
    for (role, font) in &print.fonts {
        let size = font.points().map(|pt| pt / scale);
        if let Some(face) = style.header.get_mut(role) {
            if font.family.is_some() {
                face.family.clone_from(&font.family);
            }
            face.size = size.unwrap_or(face.size);
            face.bold = font.bold.or(face.bold);
            face.italic = font.italic.unwrap_or(false);
            continue;
        }
        match role.as_str() {
            "note" => {
                style
                    .font
                    .key_meter
                    .get_or_insert_with(|| original_note.clone());
                apply(&mut style.font.note, font);
                style.look.note_bold = font.bold.unwrap_or(style.look.note_bold);
                if let Some(size) = size {
                    style.vertical.barline_height *= size / style.size.note;
                    style.size.note = size;
                }
            }
            "keyMeter" => {
                apply(
                    style
                        .font
                        .key_meter
                        .get_or_insert_with(|| original_note.clone()),
                    font,
                );
                style.font.meter_text = true;
                style.size.key_meter = size.unwrap_or(style.size.key_meter);
            }
            "lyric" => {
                apply(&mut style.font.lyric, font);
                style.size.lyric = size.unwrap_or(style.size.lyric);
            }
            "expression" => {
                let mut face = style.font.text.clone();
                apply(&mut face, font);
                style.font.expression = Some(face);
                style.size.words = size.unwrap_or(style.size.words);
            }
            _ => {}
        }
    }
}
