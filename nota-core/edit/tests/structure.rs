mod common;
use common::*;
use nota_edit::*;
use nota_score::*;
use nota_script::write;

fn remove(e: &mut EditorSession, i: usize) {
    let measure = music(e).measures[i].id;
    e.apply(Command::DeleteMeasure {
        measure,
        keep_relative: false,
        cascade: false,
    })
    .unwrap();
}
fn insert(e: &mut EditorSession, i: usize) {
    let before = music(e).measures[i].id;
    e.apply(Command::InsertMeasure {
        before: Some(before),
        voice: None,
        keep_relative: false,
    })
    .unwrap();
}
#[test]
fn deleting_measure_keeps_only_repeat_directions_with_surviving_content() {
    for (source, i, expected) in [
        ("|: C4 | D4 :|", 1, "|: C4 :|"),
        ("C4 :|: D4", 0, "|: D4"),
        ("C4 :|x3 D4 |: E4", 1, "C4 :|x3: E4"),
        ("|: C4 :| D4", 0, "D4"),
    ] {
        let mut e = editor(source);
        let old = e.score().clone();
        remove(&mut e, i);
        assert_eq!(write(e.score()).unwrap(), expected);
        e.undo();
        assert_eq!(e.score(), &old);
    }
}

#[test]
fn inserted_bar_is_outside_both_endings() {
    let mut e = editor("|: C4 | [1 D4] :| [2 E4] |]");
    let old = e.score().clone();
    insert(&mut e, 2);
    let m = music(&e);
    assert_eq!(play_order(e.score()).unwrap(), [1, 2, 1, 3, 4]);
    assert!(timing(e.score()).unwrap().issues.is_empty());
    let endpoints: Vec<_> = m
        .marks
        .iter()
        .filter_map(|m| match m.kind {
            MarkKind::Ending { start, end, .. } => Some((start, end)),
            _ => None,
        })
        .collect();
    assert!(endpoints.contains(&(m.boundaries[1].id, m.boundaries[2].id)));
    assert!(endpoints.contains(&(m.boundaries[3].id, m.boundaries[4].id)));
    e.undo();
    assert_eq!(e.score(), &old);
}

#[test]
fn deleting_first_bar_promotes_key_meter_and_clef() {
    let mut e = editor(
        "[nota key=G,time=4/4] C4/1 | !toClef(bass) !toKey(C,cancel=true) !toTime(3/4) C3/2.",
    );
    remove(&mut e, 0);
    let m = music(&e);
    assert_eq!(m.parts[0].staves[0].clef, Clef::Bass);
    assert_eq!(m.key, "C");
    assert_eq!(
        m.meter.capacity().unwrap(),
        Some(Fraction::new(3, 4).unwrap())
    );
    assert!(!m.measures[0].cancel);
    assert!(m.marks.is_empty());
}

#[test]
fn independent_split_of_multirest_and_undo() {
    let mut e = editor("[nota time=4/4] !voice(a){!multiRest(4)} !voice(b){E4 | D4 | C4 | B3}");
    let old = e.score().clone();
    insert(&mut e, 2);
    assert_eq!(music(&e).groups.len(), 2);
    assert!(write(e.score())
        .unwrap()
        .contains("!multiRest(2) | !empty | !multiRest(2)"));
    e.undo();
    assert_eq!(e.score(), &old);
    let m = music(&e);
    let measure = m.measures[1].id;
    let voice = m.parts[0].voices[0].id;
    e.apply(Command::Insert {
        at: Position {
            measure: Some(measure),
            voice: Some(voice),
            stay: true,
            ..Default::default()
        },
        input: chord('F', 4),
    })
    .unwrap();
    let s = write(e.score()).unwrap();
    assert!(s.contains("!barRest | F4 | !multiRest(2)"), "{s}");
    assert!(s.contains("E4 | D4 | C4 | B3"));
}

#[test]
fn source_mode_preserves_boundaries_inside_repeat_groups() {
    let mut e = editor("[nota time=4/4] C4/1 | D4/1 | !repeatBars(2)");
    let cmd = Command::SetBoundary {
        boundary: music(&e).boundaries[3].id,
        line: Some(Barline::Double),
        flow: None,
    };
    e.apply_checked(cmd, |s| write(s).map(drop)).unwrap();
    let mut e = editor(&write(e.score()).unwrap());
    assert_eq!(music(&e).boundaries[3].line, Barline::Double);
    let group = music(&e).groups[0].id;
    e.apply(Command::ExpandRepeat { group }).unwrap();
    assert_eq!(events(&e).len(), 4);
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=4/4] C4/1 | D4/1 | C4/1 || D4/1"
    );
}

#[test]
fn missing_source_can_be_repaired_and_future_changes_must_be_explicit() {
    let mut e = editor("[nota time=4/4] !repeatBar");
    insert(&mut e, 0);
    let at = Position {
        measure: Some(music(&e).measures[0].id),
        ..Default::default()
    };
    e.apply(Command::Insert {
        at,
        input: chord('E', 1),
    })
    .unwrap();
    assert!(timing(e.score()).unwrap().issues.is_empty());
    let before = Some(music(&e).measures[1].id);
    assert!(e
        .apply(Command::InsertMeasure {
            before,
            voice: None,
            keep_relative: false
        })
        .is_err());
    e.apply(Command::InsertMeasure {
        before,
        voice: None,
        keep_relative: true,
    })
    .unwrap();
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=4/4] E4/1 | !empty | !repeatBar"
    );
}

#[test]
fn split_default_lane_creates_writable_voices_or_a_brace_and_moves_the_selected_music() {
    for staff in [
        None,
        Some(NewStaff {
            name: "lower".into(),
            clef: Clef::Bass,
            brace: true,
        }),
    ] {
        let mut e = editor("C4 !slur{D4 E4} F4");
        let old = e.score().clone();
        let ids = events(&e);
        let brace = staff.is_some();
        let cmd = Command::SplitVoice {
            start: ids[1],
            end: ids[2],
            name: "other".into(),
            staff,
        };
        e.apply_checked(cmd, |s| write(s).map(drop)).unwrap();
        let out = write(e.score()).unwrap();
        assert_eq!(out.contains("!group(brace)"), brace, "{out}");
        assert!(out.contains("!voice(other){!skip/4 !slur{D4 E4}}"), "{out}");
        let loaded = editor(&out);
        assert_eq!(music(&loaded).voices().count(), 2);
        e.undo();
        assert_eq!(e.score(), &old);
    }
}

#[test]
fn filling_from_selection_extends_only_the_current_lane_and_preserves_final_bar() {
    let mut e = editor("!voice(a){C4 | D4 |]} !voice(b){C3 | D3 |]}");
    let old = e.score().clone();
    let focus = events(&e)[2];
    e.select(Selection {
        events: vec![focus],
        ..Default::default()
    })
    .unwrap();
    let cmd = serde_json::from_str(r#"{"type":"fillBars","count":3,"kind":"MultiRest"}"#).unwrap();
    e.apply_checked(cmd, |s| write(s).map(drop)).unwrap();
    let m = music(&e);
    assert_eq!(m.measures.len(), 4);
    assert_eq!(m.measures[2].voices.len(), 1);
    assert_eq!(m.boundaries[4].line, Barline::Final);
    let s = write(e.score()).unwrap();
    assert!(s.contains("!multiRest(3)"), "{s}");
    let loaded = editor(&s);
    assert_eq!(music(&loaded).measures.len(), 4);
    e.undo();
    assert_eq!(e.score(), &old);
    let cmd = serde_json::from_str(r#"{"type":"fillBar","kind":"blankBar"}"#).unwrap();
    e.apply(cmd).unwrap();
    assert!(write(e.score()).unwrap().contains("C4 | _"));
}

#[test]
fn replacing_the_head_of_a_multirest_preserves_the_remaining_bars() {
    let mut e = editor("!multiRest(4) | G4");
    let m = music(&e);
    let voice = m.parts[0].voices[0].id;
    let start = m.measures[0].id;
    let second = m.measures[1].id;
    let original = e.score().clone();
    e.apply(Command::FillBar {
        voice: Some(voice),
        measure: Some(start),
        kind: InputKind::BarRest,
    })
    .unwrap();
    assert_eq!(write(e.score()).unwrap(), "!barRest | !multiRest(3) | G4");
    e.undo();
    assert_eq!(e.score(), &original);
    e.apply(Command::GroupBars {
        voice,
        start,
        end: second,
        kind: BarGroupKind::MultiRest,
    })
    .unwrap();
    assert_eq!(
        write(e.score()).unwrap(),
        "!multiRest(2) | !multiRest(2) | G4"
    );
}
