mod common;

use common::*;
use nota_edit::{Command, EditorSession, Position, Selection};
use nota_score::{timing, TimeIssueKind};
use nota_script::{parse, write};

fn add(count: u16) -> Command {
    Command::InsertBlankMeasures { after: None, count }
}

fn source(e: &EditorSession) -> String {
    let out = write(e.score()).unwrap();
    assert_eq!(write(&parse(&out).unwrap()).unwrap(), out);
    out
}

#[test]
fn first_blank_consecutive_clicks_and_batch_undo() {
    let mut e = editor("");
    let click = serde_json::from_str(r#"{"type":"insertBlankMeasures"}"#).unwrap();
    e.apply(click).unwrap();
    assert_eq!(source(&e), "_");
    e.apply(add(1)).unwrap();
    assert_eq!(source(&e), "_ | _");
    e.apply(add(3)).unwrap();
    assert_eq!(source(&e), "_ | _ | _ | _ | _");
    assert_eq!(e.selection().measure, Some(music(&e).measures[4].id));
    e.undo();
    assert_eq!(source(&e), "_ | _");
    e.undo();
    e.undo();
    assert!(music(&e).measures.is_empty());
    assert!(music(&e).boundaries.is_empty());
    e.redo();
    assert_eq!(source(&e), "_");
    e.apply(add(256)).unwrap();
    assert_eq!(music(&e).measures.len(), 257);
}

#[test]
fn insertion_follows_selected_note_or_appends_before_final_line() {
    let mut e = editor("[nota time=2/4] C4 D4 | !toTime(3/4) G4/2. |]");
    e.select(Selection {
        events: vec![events(&e)[1]],
        ..Default::default()
    })
    .unwrap();
    e.apply(add(2)).unwrap();
    e.apply(add(1)).unwrap();
    assert_eq!(
        source(&e),
        "[nota time=2/4] C4 D4 | _ | _ | _ | !toTime(3/4) G4/2. |]"
    );
    e.select(Selection::default()).unwrap();
    e.apply(add(2)).unwrap();
    assert_eq!(
        source(&e),
        "[nota time=2/4] C4 D4 | _ | _ | _ | !toTime(3/4) G4/2. | _ | _ |]"
    );
    assert!(timing(e.score()).unwrap().issues.is_empty());
}

#[test]
fn clear_keeps_measure_identity_meter_boundaries_and_participating_voices() {
    let mut e = editor("[nota time=2/4] !voice(a){C4 D4 || !toTime(3/4) !slur{D4 E4} F4 |]} !voice(b){!absent | !pp C3/2.}");
    let old = e.score().clone();
    let measure = music(&e).measures[1].id;
    let last = *events(&e).last().unwrap();
    let active = music(&e).index().unwrap().events[&last].voice;
    e.select(Selection {
        events: vec![last],
        ..Default::default()
    })
    .unwrap();
    e.apply(Command::ClearMeasure { measure }).unwrap();
    assert_eq!(
        source(&e),
        "[nota time=2/4] !voice(a){C4 D4 || !toTime(3/4) !empty |]} !voice(b){!absent | !empty}"
    );
    assert_eq!(music(&e).boundaries, old.music().unwrap().boundaries);
    assert_eq!(e.selection().measure, Some(measure));
    assert_eq!(e.selection().voice, Some(active));
    assert!(e.selection().events.is_empty());
    let issues = timing(e.score()).unwrap().issues;
    assert_eq!(issues.len(), 2);
    assert!(issues
        .iter()
        .all(|i| i.kind == TimeIssueKind::Underfull && i.measure == measure));
    e.apply(Command::Insert {
        at: Position {
            measure: Some(measure),
            stay: true,
            ..Default::default()
        },
        input: chord('G', 4),
    })
    .unwrap();
    assert!(source(&e).contains("!voice(b){!absent | G4}"));
    e.undo();
    e.undo();
    assert_eq!(&old, e.score());
    assert_eq!(e.selection().events, [last]);
    e.apply(add(1)).unwrap();
    assert!(source(&e).contains("!voice(b){!absent | !pp C3/2. | _}"));
    assert!(timing(e.score()).unwrap().issues.is_empty());
}

#[test]
fn clear_leaves_score_changes_and_navigation_in_place() {
    let mut e = editor("[nota time=4/4] |: C4/1 | !lineBreak [1 !toKey(G) !toTime(3/4) !toClef(bass) D3/2.] :| [2 G3/2.] |]");
    let measure = music(&e).measures[1].id;
    let order = nota_score::play_order(e.score()).unwrap();
    e.apply(Command::ClearMeasure { measure }).unwrap();
    let text = source(&e);
    for marker in [
        "!lineBreak",
        "!toKey(G)",
        "!toTime(3/4)",
        "!toClef(bass)",
        "!empty",
    ] {
        assert!(text.contains(marker), "{text} 缺少 {marker}");
    }
    assert_eq!(
        nota_score::play_order(&parse(&text).unwrap()).unwrap(),
        order
    );
}

#[test]
fn insertion_preserves_absence_and_clear_splits_only_the_touched_rest() {
    let mut e =
        editor("!voice(a){!multiRest(5)} !voice(b){!absent | !absent | !absent | !absent | C3}");
    let measure = music(&e).measures[2].id;
    e.apply(Command::ClearMeasure { measure }).unwrap();
    e.apply(Command::InsertBlankMeasures {
        after: Some(measure),
        count: 1,
    })
    .unwrap();
    assert_eq!(source(&e), "!voice(a){!multiRest(2) | !empty | _ | !multiRest(2)} !voice(b){!absent | !absent | !absent | !absent | !absent | C3}");
}

#[test]
fn invalid_count_and_changed_repeat_source_do_not_mutate_score() {
    let mut e = editor("C4 | !repeatBar");
    let measure = music(&e).measures[0].id;
    for cmd in [
        add(0),
        add(257),
        Command::ClearMeasure { measure },
        Command::InsertBlankMeasures {
            after: Some(measure),
            count: 2,
        },
    ] {
        assert!(e.apply(cmd).is_err());
        assert!(!e.can_undo());
        assert_eq!(source(&e), "C4 | !repeatBar");
    }
}
