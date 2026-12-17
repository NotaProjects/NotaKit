mod common;
use common::{editor, events, music};
use nota_edit::*;
use nota_score::*;
use nota_script::write;

fn meter(e: &mut EditorSession, n: u16, d: u16, at: Option<MeasureId>) {
    let command = Command::SetMeter {
        measure: at,
        meter: Meter::Fixed {
            groups: vec![n],
            unit: d,
        },
    };
    e.apply_checked(command, |score| write(score).map(|_| ()))
        .unwrap();
}

#[test]
fn changes_the_grid_not_the_melody_and_undo_restores_the_original_bars() {
    let mut e = editor("[nota time=4/4] C4 | D4 E4 F4 G4 A4 B4 C5 D5 |]");
    let old = e.score().clone();
    let ids = events(&e);
    meter(&mut e, 3, 4, None);
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=3/4] C4 D4 E4 | F4 G4 A4 | B4 C5 D5 |]"
    );
    assert_eq!(ids, events(&e));
    assert!(timing(e.score()).unwrap().issues.is_empty());
    e.undo();
    assert_eq!(e.score(), &old);
    e.redo();
    meter(&mut e, 4, 4, None);
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=4/4] C4 D4 E4 F4 | G4 A4 B4 C5 | D5 |]"
    );
    e.apply(Command::Insert {
        at: Position::default(),
        input: common::chord('E', 4),
    })
    .unwrap();
    assert!(write(e.score()).unwrap().ends_with("| D5 E4 |]"));
}

#[test]
fn split_chord_keeps_lyrics_and_outgoing_ties_and_parallel_rests() {
    let mut e = editor(
        r#"[nota time=4/4] !voice(a){!lyric("风") <C4~ E4>/1 | <C4 E4>/2} !voice(b){R/1 | R/2}"#,
    );
    meter(&mut e, 3, 4, None);
    let text = write(e.score()).unwrap();
    assert_eq!(music(&e).measures.len(), 2);
    assert!(timing(e.score()).unwrap().issues.is_empty(), "{text}");
    assert!(
        text.contains(r#"!lyric("风") <C4~ E4~>/2. | <C4~ E4> <C4 E4>/2"#),
        "{text}"
    );
    assert!(text.contains("R/2. | R R/2"), "{text}");
}

#[test]
fn mid_score_change_has_local_scope_and_preserves_explicit_spaces_and_structural_edges() {
    let mut e =
        editor("[nota time=4/4] C4/1 | D4 E4 _/4 F4 | _ | G4 A4 | !toTime(3/8) X/8 X/8 X/8 |]");
    let id = music(&e).measures[1].id;
    meter(&mut e, 2, 4, Some(id));
    assert_eq!(write(e.score()).unwrap(), "[nota time=4/4] C4/1 | !toTime(2/4) D4 E4 | _/4 F4 | _ | G4 A4 | !toTime(3/8) X/8 X/8 X/8 |]");
    e.apply(Command::ClearMeter { measure: id }).unwrap();
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=4/4] C4/1 | D4 E4 _/4 F4 | _ | G4 A4 | !toTime(3/8) X/8 X/8 X/8 |]"
    );
}

#[test]
fn compound_meter_respects_tuplets_pickups_and_repeats() {
    let mut e = editor("[nota time=4/4] |: !pickup G4/8 | !triplet{C4/8 D4/8 E4/8} X/4 R/2 :|");
    meter(&mut e, 3, 8, None);
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=3/8] |: !pickup G4/8 | !triplet{C4/8 D4/8 E4/8} X/8 | X/8 R | R :|"
    );
}
