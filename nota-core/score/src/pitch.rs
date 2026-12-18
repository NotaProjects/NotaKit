use crate::{Pitch, Result};

pub const MAJOR: [&str; 15] = [
    "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
];
pub const MINOR: [&str; 15] = [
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

use crate::Clef;

impl Clef {
    pub fn top_step(self) -> i16 {
        match self {
            Self::Treble => 38,
            Self::Bass => 26,
            Self::Alto | Self::Percussion => 32,
            Self::Tenor => 30,
        }
    }
}

fn letter(step: char) -> Result<i16> {
    "CDEFGAB"
        .find(step)
        .map(|n| n as i16)
        .ok_or_else(|| "未知音名".into())
}
impl Pitch {
    pub fn staff_step(self) -> Result<i16> {
        Ok(7 * i16::from(self.octave) + letter(self.step)?)
    }
    pub fn semitone(self, direction: i8) -> Result<Self> {
        if !matches!(direction, -1 | 1) || !(-2..=2).contains(&self.alter) {
            return Err("半音方向或变音无效".into());
        }
        let position = self.staff_step()?;
        let half = if direction > 0 { "EB" } else { "FC" }.contains(self.step);
        if self.alter * direction < 0 || (self.alter == 0 && !half) {
            return Ok(Self {
                alter: self.alter + direction,
                ..self
            });
        }
        let adjacent = staff_pitch(position + i16::from(direction), 0)?;
        Ok(Self {
            alter: self.alter - if half { 0 } else { direction },
            ..adjacent
        })
    }
}

pub fn staff_pitch(position: i16, fifths: i8) -> Result<Pitch> {
    let step = b"CDEFGAB"[position.rem_euclid(7) as usize] as char;
    Ok(Pitch {
        step,
        octave: position.div_euclid(7).try_into().map_err(|_| "音区越界")?,
        alter: key_alter(step, fifths),
    })
}

#[derive(Clone, Copy, serde::Deserialize)]
pub enum InputName {
    Step(char),
    Degree(u8),
}
#[derive(Clone, Copy)]
pub enum Register {
    Nearby,
    Above,
    Octave(i8),
}

/// 显式数字音区以 1 为基准，字母音区以 C 为基准。就近输入无前音时从顶线下方一个八度开始。
pub fn input_pitch(
    key: &str,
    top: i16,
    reference: Option<i16>,
    name: InputName,
    register: Register,
) -> Result<Pitch> {
    let step = match name {
        InputName::Step(s) => s,
        InputName::Degree(n) => {
            if let Register::Octave(o) = register {
                return degree_pitch(key, n, o.checked_sub(4).ok_or("音区越界")?);
            }
            degree_pitch(key, n, 0)?.step
        }
    };
    let f = fifths(key)?;
    let n = letter(step)?;
    if let Register::Octave(o) = register {
        return staff_pitch(7 * i16::from(o) + n, f);
    }
    let top = i32::from(top);
    let r = reference.map(i32::from).unwrap_or(top - 7);
    let delta = (i32::from(n) - r).rem_euclid(7);
    let distance = match register {
        Register::Above => {
            if delta == 0 {
                7
            } else {
                delta
            }
        }
        _ => {
            let d = if delta > 3 { delta - 7 } else { delta };
            // 四度超出常用音区时，选反向五度以减少加线。
            if d == -3 && r + d < top - 10 && r >= top - 10 {
                d + 7
            } else if d == 3 && r + d > top + 2 && r <= top + 2 {
                d - 7
            } else {
                d
            }
        }
    };
    staff_pitch((r + distance).try_into().map_err(|_| "音区越界")?, f)
}

#[derive(serde::Serialize)]
pub struct Keyboard {
    pub first: i16,
    pub shift: i8,
    pub pitches: Vec<Pitch>,
}
pub fn pitch_keyboard(key: &str, top: i16, numbered: bool, shift: i8) -> Result<Keyboard> {
    let name = |i: usize| {
        if numbered {
            InputName::Degree(i as u8 + 1)
        } else {
            InputName::Step(b"CDEFGAB"[i] as char)
        }
    };
    let base: i8 = if top >= 32 { 4 } else { 3 };
    let octave = base.checked_add(shift).ok_or("音区越界")?;
    let start = input_pitch(key, top, None, name(0), Register::Octave(octave))?.staff_step()?;
    let octave = if start < 0 {
        octave + 1
    } else if start > 56 {
        octave - 1
    } else {
        octave
    };
    let pitches = (0..7)
        .map(|i| input_pitch(key, top, None, name(i), Register::Octave(octave)))
        .collect::<Result<Vec<_>>>()?;
    Ok(Keyboard {
        first: pitches[0].staff_step()?,
        shift: octave - base,
        pitches,
    })
}
