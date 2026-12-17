mod common;
use common::*;
use nota_edit::*;
use nota_score::*;
use nota_script::write;

#[test]
fn json_input_first_note_and_branch_ids() {
    let mut e = EditorSession::new(NotaScore::default()).unwrap();
    let command=serde_json::from_str(r#"{"type":"insert","input":{"kind":{"chord":[{"step":"G","alter":0,"octave":4}]},"duration":{"unit":8,"dots":0}}}"#).unwrap();
    let first = e.apply(command).unwrap().selection.events[0];
    assert_eq!(write(e.score()).unwrap(), "G4/8");
    assert!(e.undo());
    assert!(music(&e).boundaries.is_empty());
    let input = chord('F', 8);
    e.apply(Command::Insert {
        at: Position::default(),
        input,
    })
    .unwrap();
    assert_ne!(events(&e)[0], first);
    assert!(!e.redo());
}

#[test]
fn preview_cursor_and_batch_are_transactional() {
    let mut e = editor("C4 D4");
    let ids = events(&e);
    e.select(Selection {
        events: vec![ids[1], ids[0], ids[1]],
        ..Default::default()
    })
    .unwrap();
    let note = music(&e).index().unwrap().events[&ids[1]].event.notes()[0].id;
    let pitch = Pitch {
        step: 'G',
        alter: 1,
        octave: 4,
    };
    let change = Command::SetPitch { note, pitch };
    assert_eq!(
        write(&e.preview(change.clone()).unwrap()).unwrap(),
        "C4 G#4"
    );
    let invalid = Command::Batch {
        commands: vec![change.clone(), Command::DeleteNote { note: NoteId(0) }],
    };
    assert!(e.apply(invalid).is_err());
    assert_eq!(write(e.score()).unwrap(), "C4 D4");
    assert_eq!(e.selection().events, [ids[1], ids[0]]);
    assert!(!e.can_undo());
    e.apply(change).unwrap();
    e.display(View::Mixed);
    e.undo();
    assert_eq!(e.selection().events, [ids[1], ids[0]]);
    assert_eq!(write(e.score()).unwrap(), "[nota view=mixed] C4 D4");
    assert!(!e.can_undo());
}

#[test]
fn continuous_input_reuses_existing_empty_bar_and_stops_before_existing_music() {
    let mut e =
        editor("[nota time=4/4] !voice(a){C4/1 | !empty | E4} !voice(b){C3/1 | D3/1 | E3/1}");
    let m = music(&e);
    let voice = m.parts[0].voices[0].id;
    let measure = m.measures[0].id;
    let first = Position {
        measure: Some(measure),
        voice: Some(voice),
        ..Default::default()
    };
    let out = e
        .apply(Command::Insert {
            at: first,
            input: chord('D', 1),
        })
        .unwrap();
    assert_eq!(out.selection.measure, Some(music(&e).measures[1].id));
    let next = Position {
        after: Some(out.selection.events[0]),
        ..Default::default()
    };
    let out = e
        .apply(Command::Insert {
            at: next,
            input: chord('A', 4),
        })
        .unwrap();
    assert!(!out.changed && !out.warnings.is_empty());
    assert_eq!(out.selection.measure, Some(music(&e).measures[2].id));
    assert!(write(e.score()).unwrap().contains("C4/1 | D4/1 | E4"));
    assert!(e.undo());
    assert!(!e.can_undo());
}

#[test]
fn symbols_do_not_overwrite_existing_measures() {
    let mut e = editor("C4");
    let cmd = Command::SetSymbols {
        symbols: vec!["sharp".into()],
    };
    assert!(e.apply(cmd.clone()).is_err());
    let measure = music(&e).measures[0].id;
    e.apply(Command::DeleteMeasure {
        measure,
        keep_relative: false,
        cascade: false,
    })
    .unwrap();
    e.apply(cmd).unwrap();
    assert_eq!(write(e.score()).unwrap(), "!symbol(sharp)");
    e.apply(Command::SetSymbols { symbols: vec![] }).unwrap();
    assert!(music(&e).measures.is_empty());
    e.undo();
    assert_eq!(write(e.score()).unwrap(), "!symbol(sharp)");
}
