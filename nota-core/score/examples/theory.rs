//! 供同步的文件转换器离线使用，输出普通 JSON，不引入 WASM 或运行时依赖。
use nota_score::{degree_pitch, key_alter, Duration, Meter, MAJOR, MINOR};
use serde_json::json;

fn main() {
    let steps = "CDEFGAB";
    let mut keys = vec![];
    let mut lengths = vec![];
    for (i, key) in MAJOR.iter().enumerate() {
        let fifths = i as i8 - 7;
        let pitch = degree_pitch(key, 1, 0).unwrap();
        let tonic = (pitch.octave - 4) * 7 + steps.find(pitch.step).unwrap() as i8;
        let alters: Vec<_> = steps.chars().map(|s| key_alter(s, fifths)).collect();
        keys.push(json!({ "major": key, "minor": MINOR[i], "tonic": tonic, "alters": alters }));
    }
    for unit in (1..=u16::MAX).filter(|u| u.is_power_of_two()) {
        let row: Vec<_> = (0..=u8::MAX)
            .map_while(|dots| Duration { unit, dots }.value().ok().map(|v| v.as_f64()))
            .collect();
        if !row.is_empty() {
            lengths.push(row);
        }
    }
    println!(
        "{}",
        json!({ "keys": keys, "steps": steps, "maxBeats": Meter::MAX_BEATS, "lengths": lengths })
    );
}
