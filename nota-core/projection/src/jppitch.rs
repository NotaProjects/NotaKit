use crate::base::js;
pub const KEYS: [&str; 15] = ["bC", "bG", "bD", "bA", "bE", "bB", "F", "C", "G", "D", "A", "E", "B", "#F", "#C"];

/// `MusicCommon.keys[fifths + 7]`
pub fn key_name(fifths: f64) -> Option<&'static str> {
    js::index(fifths + 7.0).and_then(|i| KEYS.get(i).copied())
}
