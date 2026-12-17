use crate::{Pitch, Result};

const MAJOR: [&str; 15] = [
    "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
];
const MINOR: [&str; 15] = [
    "Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "C#m", "G#m", "D#m",
    "A#m",
];
pub fn fifths(key: &str) -> Result<i8> {
    let keys = if key.ends_with('m') { MINOR } else { MAJOR };
    keys.iter()
        .position(|&k| k == key)
        .map(|i| i as i8 - 7)
        .ok_or_else(|| format!("未知调号 {key}"))
}
pub fn key_alter(step: char, fifths: i8) -> i8 {
    let order = if fifths < 0 { "BEADGCF" } else { "FCGDAEB" };
    if order
        .chars()
        .take(fifths.unsigned_abs().into())
        .any(|c| c == step)
    {
        fifths.signum()
    } else {
        0
    }
}
pub fn degree_pitch(key: &str, degree: u8, shift: i8) -> Result<Pitch> {
    if !(1..=7).contains(&degree) {
        return Err("唱名应为 1 到 7".into());
    }
    let fifths = fifths(key)?;
    let first = (4 * fifths).rem_euclid(7);
    let offset = if first == 6 { -1 } else { first } + degree as i8 - 1;
    let step = b"CDEFGAB"[offset.rem_euclid(7) as usize] as char;
    let octave = 4i8
        .checked_add(offset.div_euclid(7))
        .and_then(|o| o.checked_add(shift))
        .ok_or("音区越界")?;
    Ok(Pitch {
        step,
        octave,
        alter: key_alter(step, fifths),
    })
}
