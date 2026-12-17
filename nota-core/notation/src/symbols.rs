//! 文字指示与独立符号共用同一组名称。音乐字形取自 Bravura。
pub fn words(name: &str) -> Option<&'static str> {
    Some(match name {
        "largo" => "Largo",
        "adagio" => "Adagio",
        "andante" => "Andante",
        "moderato" => "Moderato",
        "allegro" => "Allegro",
        "presto" => "Presto",
        "rit" => "rit.",
        "rall" => "rall.",
        "accel" => "accel.",
        "aTempo" => "a tempo",
        "tempoI" => "Tempo I",
        "dolce" => "dolce",
        "espressivo" => "espressivo",
        "cantabile" => "cantabile",
        "legato" => "legato",
        "cresc" => "cresc.",
        "dim" => "dim.",
        "decresc" => "decresc.",
        "dc" => "D.C.",
        "ds" => "D.S.",
        "fine" => "Fine",
        "toCoda" => "To Coda",
        "dcAlFine" => "D.C. al Fine",
        "dsAlFine" => "D.S. al Fine",
        "dcAlCoda" => "D.C. al Coda",
        "dsAlCoda" => "D.S. al Coda",
        "leftHand" => "L.H.",
        "rightHand" => "R.H.",
        _ => return None,
    })
}

pub fn dynamic(name: &str) -> Option<u32> {
    Some(match name {
        "pppp" => 0xe529,
        "ppp" => 0xe52a,
        "pp" => 0xe52b,
        "p" => 0xe520,
        "mp" => 0xe52c,
        "mf" => 0xe52d,
        "f" => 0xe522,
        "ff" => 0xe52f,
        "fff" => 0xe530,
        "ffff" => 0xe531,
        "fp" => 0xe534,
        "fz" => 0xe535,
        "sf" => 0xe536,
        "sfz" => 0xe539,
        "sffz" => 0xe53b,
        "rfz" => 0xe53d,
        _ => return None,
    })
}
fn glyph(name: &str) -> Option<u32> {
    Some(match name {
        "tempo" => 0xe1d5,
        "arpeggio" => 0xeaa9,
        "accent" => 0xe4a0,
        "marcato" => 0xe4ac,
        "staccato" => 0xe4a2,
        "staccatissimo" => 0xe4a6,
        "tenuto" => 0xe4a4,
        "fermata" => 0xe4c0,
        "fermataBelow" => 0xe4c1,
        "breath" => 0xe4ce,
        "caesura" => 0xe4d1,
        "upBow" => 0xe612,
        "downBow" => 0xe610,
        "trill" => 0xe566,
        "mordent" => 0xe56c,
        "invertedMordent" => 0xe56d,
        "turn" => 0xe567,
        "invertedTurn" => 0xe568,
        "pedal" => 0xe650,
        "pedalUp" => 0xe655,
        "segno" => 0xe047,
        "coda" => 0xe048,
        "dot" => 0xe1e7,
        "cross" => 0xe0a9,
        "sharp" => 0xe262,
        "flat" => 0xe260,
        "natural" => 0xe261,
        "treble" => 0xe050,
        "bass" => 0xe062,
        "alto" => 0xe05c,
        "repeatStart" => 0xe040,
        "repeatEnd" => 0xe041,
        _ => {
            let prefix = name
                .strip_suffix("Rest")
                .or_else(|| name.strip_suffix("Note"))?;
            let i = [
                "whole", "half", "quarter", "eighth", "16th", "32nd", "64th", "128th",
            ]
            .iter()
            .position(|&d| d == prefix)?;
            if name.ends_with("Rest") {
                0xe4e3 + i as u32
            } else {
                [
                    0xe1d2, 0xe1d3, 0xe1d5, 0xe1d7, 0xe1d9, 0xe1db, 0xe1dd, 0xe1df,
                ][i]
            }
        }
    })
}
pub fn label(name: &str) -> Option<String> {
    if let Some(text) = words(name) {
        return Some(text.into());
    }
    char::from_u32(dynamic(name).or_else(|| glyph(name))?).map(|c| c.to_string())
}
