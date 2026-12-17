use nota_notation::{derive, Notation};
use nota_score::{timing, Barline, NotaScore};
use nota_script::parse;

fn written(score: &NotaScore) -> Notation<'_> {
    derive(score, &timing(score).unwrap()).unwrap()
}

#[test]
fn accidental_signs_use_absolute_staff_and_relative_digit_spelling() {
    let score = parse("[nota key=G] F4 Fn4 F#4 !courtesy F#4").unwrap();
    let out = written(&score);
    let index = score.music().unwrap().index().unwrap();
    let printed: Vec<_> = index
        .sequence
        .iter()
        .map(|id| {
            let w = out.notes[&index.events[id].event.notes()[0].id];
            (w.degree, w.staff, w.numeric)
        })
        .collect();
    let flat_seven = (7, Some(0), Some(-1));
    let natural_seven = (7, Some(1), Some(0));
    assert_eq!(
        printed,
        [flat_seven, flat_seven, natural_seven, natural_seven]
    );
}

#[test]
fn octaves_and_simultaneous_chord_tones_do_not_cancel_each_other() {
    for chord in ["<C#4 C4>", "<C4 C#4>"] {
        let score = parse(&format!("C#4 C#5 | {chord} C4")).unwrap();
        let out = written(&score);
        let index = score.music().unwrap().index().unwrap();
        for id in &index.sequence {
            for note in index.events[id].event.notes() {
                let w = out.notes[&note.id];
                assert_eq!(w.staff, Some(note.pitch.alter));
                assert_eq!(w.numeric, Some(note.pitch.alter));
            }
        }
    }
}

#[test]
fn beat_groups_include_additive_meter_and_explicit_beam_breaks() {
    for (source, expected) in [
        ("[nota time=6/8] C4/8 D4/8 E4/8 F4/8 G4/8 A4/8", vec![3, 3]),
        ("[nota time=3+2/8] C4/8 D4/8 E4/8 F4/8 G4/8", vec![3, 2]),
        ("[nota time=2+3/8] C4/8 D4/8 E4/8 F4/8 G4/8", vec![2, 3]),
        ("[nota time=2/4] !beam{C4/8 D4/8 E4/8 F4/8}", vec![4]),
        (
            "[nota time=2/4] C4/8 !breakBeam D4/8 E4/8 F4/8",
            vec![1, 1, 2],
        ),
    ] {
        let score = parse(source).unwrap();
        let out = written(&score);
        let ids = score.music().unwrap().index().unwrap().sequence;
        let groups = ids
            .chunk_by(|a, b| out.beams[a] == out.beams[b])
            .map(|g| g.len())
            .collect::<Vec<_>>();
        assert_eq!(groups, expected, "{source}");
    }
}

#[test]
fn rest_runs_stop_at_special_barlines_and_sounding_voices() {
    let mut score = parse("[nota time=4/4] !multiRest(4)").unwrap();
    let counts = |score: &NotaScore| {
        let out = written(score);
        score
            .music()
            .unwrap()
            .measures
            .iter()
            .filter_map(|m| out.rests.get(&m.id).copied())
            .collect::<Vec<_>>()
    };
    assert_eq!(counts(&score), [4]);
    score.music_mut().unwrap().boundaries[2].line = Barline::Double;
    assert_eq!(counts(&score), [2, 2]);
    let duet = parse("!voice(a){!multiRest(2)} !voice(b){C4/1 | D4/1}").unwrap();
    assert!(counts(&duet).is_empty());
}
