use crate::header::*;
use nota_score::*;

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
pub fn harmony(name: &str) -> bool {
    matches!(name, "chord" | "function" | "roman" | "figures")
}
pub fn navigation(name: &str) -> bool {
    matches!(
        name,
        "segno"
            | "coda"
            | "toCoda"
            | "fine"
            | "dc"
            | "ds"
            | "dsAlFine"
            | "dcAlFine"
            | "dcAlCoda"
            | "dsAlCoda"
    )
}
pub fn range(name: &str) -> bool {
    matches!(
        name,
        "slur"
            | "beam"
            | "phrase"
            | "glissando"
            | "8va"
            | "8vb"
            | "15ma"
            | "15mb"
            | "circle"
            | "bracket"
            | "cresc"
            | "dim"
            | "pedal"
    )
}
fn ornament(name: &str) -> bool {
    matches!(
        name,
        "arpeggio"
            | "staccato"
            | "staccatissimo"
            | "tenuto"
            | "accent"
            | "marcato"
            | "fermata"
            | "fermataBelow"
            | "trill"
            | "mordent"
            | "invertedMordent"
            | "turn"
            | "invertedTurn"
            | "upBow"
            | "downBow"
            | "leftHand"
            | "rightHand"
            | "breath"
            | "caesura"
            | "pedal"
            | "pedalUp"
            | "dolce"
            | "cantabile"
            | "espressivo"
            | "legato"
            | "cresc"
            | "dim"
            | "decresc"
    )
}
pub fn symbol(name: &str) -> bool {
    ornament(name)
        || dynamic(name)
        || navigation(name)
        || tempo(name)
        || matches!(
            name,
            "dot"
                | "cross"
                | "sharp"
                | "flat"
                | "natural"
                | "treble"
                | "bass"
                | "alto"
                | "repeatStart"
                | "repeatEnd"
        )
        || matches!(
            name.strip_suffix("Rest")
                .or_else(|| name.strip_suffix("Note")),
            Some("whole" | "half" | "quarter" | "eighth" | "16th" | "32nd" | "64th" | "128th")
        )
}
pub fn quoted(name: &str, i: usize) -> bool {
    matches!(name, "lyric" | "figures" | "part" | "barNumber")
        || (i == 0
            && matches!(
                name,
                "text" | "chord" | "roman" | "function" | "accidental" | "label"
            ))
}
pub fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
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

pub fn fixed(name: &str) -> bool {
    tempo(name)
        || dynamic(name)
        || harmony(name)
        || matches!(name, "toClef" | "text" | "fine" | "toCoda")
}

pub fn duration(s: &str) -> Option<Duration> {
    let base = s.trim_end_matches('.');
    let d = Duration {
        unit: positive(base)?,
        dots: (s.len() - base.len()).try_into().ok()?,
    };
    d.value().ok()?;
    Some(d)
}

pub const HEADS: &[(&str, Notehead)] = &[
    ("x", Notehead::X),
    ("plus", Notehead::Plus),
    ("circleX", Notehead::CircleX),
    ("diamond", Notehead::Diamond),
    ("triangle", Notehead::Triangle),
    ("square", Notehead::Square),
    ("slash", Notehead::Slash),
    ("slashDiamond", Notehead::SlashDiamond),
];

fn tuplet_options(args: &[&str]) -> bool {
    let (mut unit, mut bracket) = (false, false);
    args.iter().all(|s| match *s {
        "bracket=true" | "bracket=false" if !bracket => {
            bracket = true;
            true
        }
        v if !unit
            && v.strip_prefix("unit=")
                .and_then(duration)
                .is_some_and(|d| d.dots == 0) =>
        {
            unit = true;
            true
        }
        _ => false,
    })
}

pub fn valid(name: &str, args: &[String], block: bool) -> bool {
    let (required, allowed) = match name {
        "group" | "tremolo" | "lyric" | "cresc" | "dim" | "pedal" => (false, true),
        "tuplet" | "triplet" | "grace" | "afterGrace" | "at" | "staff" | "part" | "voice"
        | "onStaff" => (true, true),
        n if range(n) => (true, true),
        _ => (false, false),
    };
    if block && !allowed || !block && required {
        return false;
    }
    let a: Vec<_> = args.iter().map(String::as_str).collect();
    let a = a.as_slice();
    let note_index = |s: &str| s.strip_prefix("note=").and_then(positive).is_some();
    match name {
        "tempo" => valid_tempo(args),
        "text" => matches!(a, [_] | [_, "above" | "below"]),
        "label" | "chord" | "roman" | "function" => a.len() == 1,
        "figures" | "lyric" => {
            !a.is_empty() && a.len() <= u16::MAX as usize && a.iter().any(|s| !s.is_empty())
        }
        "toClef" => matches!(a,[c] if parse_clef(c).is_some()),
        "toTime" => matches!(a,[m] if parse_meter(m).is_some()),
        "toKey" => matches!(a,[k]|[k,"cancel=true"|"cancel=false"] if valid_key(k)),
        "space" => matches!(a,[s] if valid_length(s)),
        "end" => matches!(a,[s] if identifier(s)),
        "part" | "voice" | "barNumber" => a.len() == 1,
        "voiceOrder" => !a.is_empty() && a.iter().all(|n| positive(n).is_some()),
        "onStaff" => matches!(a,[s] if !s.is_empty()),
        "staff" => matches!(a,[_,c] if parse_clef(c).is_some()),
        "group" if block => matches!(a, ["brace" | "bracket"]),
        "group" => {
            matches!(a, ["brace" | "bracket", _, _, ..] if a[1..].iter().all(|n| positive(n).is_some()))
        }
        n if block && range(n) => true,
        "start" => matches!(a,[kind,label,..] if range(kind)&&identifier(label)),
        "at" => matches!(a, [_] | [_, _]),
        "tuplet" => {
            matches!(a,[x,y,opts @ ..] if positive(x).is_some() && positive(y).is_some() && tuplet_options(opts))
        }
        "triplet" => tuplet_options(a),
        "tremolo" => matches!(a, ["1" | "2" | "3" | "4"]),
        "head" => matches!(a, [_] | [_, _]) && (a.len() == 1 || note_index(a[1])),
        "finger" | "accidental" => {
            if !(a.len() == 1 || a.len() == 2 && note_index(a[1])) {
                return false;
            }
            if name == "finger" {
                !a[0].is_empty()
            } else {
                matches!(a[0], "bb" | "b" | "n" | "#" | "##")
            }
        }
        "courtesy" => a.is_empty() || matches!(a,[v] if note_index(v)),
        "groupBars" => {
            matches!(a,["multiRest" | "repeatBars",v] if positive(v).is_some_and(|n|n>=2))
        }
        "multiRest" | "repeatBars" => matches!(a,[v] if positive(v).is_some_and(|n|n>=2)),
        "symbol" => matches!(a,[s] if !s.is_empty()),
        n if navigation(n) => {
            a.is_empty()
                || a.len()
                    == match n {
                        "dc" | "dcAlFine" | "fine" => 0,
                        "dsAlCoda" => 2,
                        _ => 1,
                    }
        }
        "noVoice" | "hidden" | "grace" | "afterGrace" | "pickup" | "lineBreak" | "pageBreak"
        | "breakBeam" | "empty" | "absent" | "barRest" | "repeatBar" | "repeatBeat" => a.is_empty(),
        n => a.is_empty() && (tempo(n) || dynamic(n) || ornament(n) || range(n)),
    }
}
