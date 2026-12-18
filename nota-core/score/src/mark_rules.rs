use crate::{Scope, Voice};
pub fn dynamic(name: &str) -> bool {
    matches!(
        name,
        "pppp"
            | "ppp"
            | "pp"
            | "p"
            | "mp"
            | "mf"
            | "f"
            | "ff"
            | "fff"
            | "ffff"
            | "sf"
            | "sfz"
            | "sffz"
            | "fp"
            | "fz"
            | "rfz"
    )
}
pub fn tempo(name: &str) -> bool {
    matches!(
        name,
        "tempo"
            | "largo"
            | "adagio"
            | "andante"
            | "moderato"
            | "allegro"
            | "presto"
            | "rit"
            | "rall"
            | "accel"
            | "aTempo"
            | "tempoI"
    )
}
pub fn scope(name: &str, voice: &Voice) -> Scope {
    if tempo(name) {
        Scope::Global
    } else if matches!(name, "pedal" | "pedalUp" | "toClef") {
        Scope::Staff(voice.staff)
    } else {
        Scope::Voice(voice.id)
    }
}
