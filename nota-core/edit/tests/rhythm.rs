mod common;
use common::*;
use nota_edit::*;
use nota_score::*;
use nota_script::write;

fn retime(e: &mut EditorSession, event: EventId, unit: u16) {
    e.apply(Command::SetDuration {
        event,
        duration: Duration { unit, dots: 0 },
    })
    .unwrap();
}

#[test]
fn draft_text_and_paste_consume_adjacent_rests_equally() {
    let mut e = editor("C4 D4");
    let c = events(&e)[0];
    retime(&mut e, c, 8);
    let source = write(e.score()).unwrap();
    assert_eq!(source, "C4/8 R/8 D4");
    let mut plain = editor(&source);
    let c2 = events(&plain)[0];
    retime(&mut plain, c2, 4);
    assert_eq!(write(plain.score()).unwrap(), "C4 D4");
    let json = serde_json::to_string(&e.draft()).unwrap();
    let mut e = EditorSession::restore(serde_json::from_str(&json).unwrap()).unwrap();
    let rest = events(&e)[1];
    let d = events(&e)[2];
    e.apply(Command::CopyRange {
        start: c,
        end: rest,
        at: Position {
            after: Some(d),
            ..Default::default()
        },
    })
    .unwrap();
    let copied = events(&e)[3];
    retime(&mut e, copied, 4);
    retime(&mut e, c, 4);
    assert_eq!(write(e.score()).unwrap(), "C4 D4 C4");
    e.undo();
    retime(&mut e, c, 4);
    assert_eq!(write(e.score()).unwrap(), "C4 D4 C4");
}

#[test]
fn lengthening_uses_only_the_required_time_from_consecutive_plain_rests() {
    for (source, index, expected) in [
        ("C4/8 R/16 R D4", 0, "C4 R/8. D4"),
        ("C4/8 R/16 D4 R/8", 0, "C4 D4 R/8"),
        ("C4/8 !hidden R/8 R/8", 0, "C4 !hidden R/8 R/8"),
        ("C4/8 | R/8 D4", 0, "C4 | R/8 D4"),
        (
            "!triplet{D4/8 E4/8 C4/8} R/8",
            2,
            "!tuplet(3,2,unit=8){D4/8 E4/8 C4} R/8",
        ),
    ] {
        let mut e = editor(source);
        let c = events(&e)[index];
        retime(&mut e, c, 4);
        assert_eq!(write(e.score()).unwrap(), expected);
    }
}

#[test]
fn tremolo_retime_at_either_end_preserves_marked_rest() {
    let mut e = editor("[nota time=4/4] !tremolo(3){C4/2 G4/2} R/2");
    let ids = events(&e);
    let original = e.score().clone();
    retime(&mut e, ids[0], 4);
    assert!(timing(e.score()).unwrap().issues.is_empty());
    retime(&mut e, ids[1], 2);
    assert_eq!(e.score(), &original);
    e.undo();
    let rest = events(&e)[2];
    e.apply(Command::AddMark {
        kind: MarkKind::Point {
            scope: Scope::Voice(music(&e).parts[0].voices[0].id),
            name: "sfz".into(),
            args: vec![],
            anchor: Anchor::Before(rest),
        },
    })
    .unwrap();
    retime(&mut e, ids[1], 2);
    assert!(write(e.score()).unwrap().contains("!sfz R"));
    assert_eq!(
        timing(e.score()).unwrap().issues[0].kind,
        TimeIssueKind::Overfull
    );
    e.undo();
    e.undo();
    e.undo();
    e.apply(Command::DeleteEvent { event: ids[1] }).unwrap();
    assert_eq!(write(e.score()).unwrap(), "[nota time=4/4] C4 R/2");
    assert_eq!(
        timing(e.score()).unwrap().issues[0].difference,
        Some(Fraction::new(1, 4).unwrap())
    );
    e.undo();
    assert_eq!(e.score(), &original);
}

#[test]
fn extreme_tremolo_delete_is_atomic() {
    let mut e = editor("!tremolo(2){C4/128 G4/128}");
    let ids = events(&e);
    assert!(e.apply(Command::DeleteEvent { event: ids[0] }).is_err());
    assert!(!e.can_undo());
    e.apply(Command::DeleteEvents { events: ids }).unwrap();
    assert_eq!(write(e.score()).unwrap(), "!empty");
}

#[test]
fn complete_tuplet_by_absorbing_or_appending_without_eating_rests() {
    let mut e = editor("!triplet{C4/8 C4/8} D4/8 R/8 G4");
    let t = timing(e.score()).unwrap();
    let group = *t.tuplets.keys().next().unwrap();
    let ids = events(&e);
    e.apply(Command::AbsorbNext { group }).unwrap();
    assert_eq!(write(e.score()).unwrap(), "!triplet{C4/8 C4/8 D4/8} R/8 G4");
    assert_eq!(events(&e), ids);
    assert!(e.apply(Command::AbsorbNext { group }).is_err());
    e.undo();
    e.apply(Command::Insert {
        at: Position {
            group: Some(group),
            ..Default::default()
        },
        input: chord('E', 8),
    })
    .unwrap();
    assert_eq!(
        write(e.score()).unwrap(),
        "!triplet{C4/8 C4/8 E4/8} D4/8 R/8 G4"
    );
    assert!(e.selection().group.is_none());
}

#[test]
fn remaining_tuplet_preserves_unit_and_does_not_pull_events_across_boundary() {
    let mut e = editor("!triplet{C4/8 D4/16 E4/16 F4/8} | G4");
    let original = timing(e.score()).unwrap();
    let group = *original.tuplets.keys().next().unwrap();
    let ids = events(&e);
    e.apply(Command::DeleteEvents {
        events: vec![ids[0], ids[3]],
    })
    .unwrap();
    assert_eq!(
        timing(e.score()).unwrap().tuplets[&group].target,
        Fraction::new(3, 8).unwrap()
    );
    assert!(write(e.score()).unwrap().contains("unit=8"));
    assert!(e.apply(Command::AbsorbNext { group }).is_err());
}
