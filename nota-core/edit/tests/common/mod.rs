use nota_edit::*;
use nota_score::*;
use nota_script::parse;

pub fn editor(source: &str) -> EditorSession {
    EditorSession::new(parse(source).unwrap()).unwrap()
}

pub fn music(e: &EditorSession) -> &Music {
    e.score().music().unwrap()
}

pub fn events(e: &EditorSession) -> Vec<EventId> {
    music(e).index().unwrap().sequence
}

pub fn chord(step: char, unit: u16) -> Input {
    Input {
        kind: InputKind::Chord(vec![Pitch {
            step,
            alter: 0,
            octave: 4,
        }]),
        duration: Some(Duration { unit, dots: 0 }),
    }
}
