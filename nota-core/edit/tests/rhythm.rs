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
fn lengthening_overwrites_beats_and_undo_restores_their_marks() {
    let mut e = editor(r#"[nota time=4/4] C4 !lyric("风") !finger(2) D4 E4 F4"#);
    let original = e.score().clone();
    let ids = events(&e);
    retime(&mut e, ids[0], 2);
    assert_eq!(write(e.score()).unwrap(), "[nota time=4/4] C4/2 E4 F4");
    assert_eq!(events(&e), [ids[0], ids[2], ids[3]]);
    assert!(timing(e.score()).unwrap().issues.is_empty());
    retime(&mut e, ids[0], 4);
    assert_eq!(write(e.score()).unwrap(), "[nota time=4/4] C4 R E4 F4");
    e.undo();
    e.undo();
    assert_eq!(e.score(), &original);
}

#[test]
fn dot_partially_covers_a_chord_and_removing_it_fills_only_the_gap() {
    let mut e = editor(r#"[nota time=4/4] C4 !lyric("风") <D4 F4> E4 F4"#);
    let ids = events(&e);
    e.apply(Command::SetDuration {
        event: ids[0],
        duration: Duration { unit: 4, dots: 1 },
    })
    .unwrap();
    assert_ne!(events(&e)[1], ids[1]);
    assert_eq!(events(&e)[2..], ids[2..]);
    assert_eq!(write(e.score()).unwrap(), "[nota time=4/4] C4/4. R/8 E4 F4");
    retime(&mut e, ids[0], 4);
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=4/4] C4 R/8 R/8 E4 F4"
    );
    assert!(timing(e.score()).unwrap().issues.is_empty());
}

#[test]
fn lengthening_across_the_bar_trims_only_the_current_voice() {
    let mut e = editor("[nota time=4/4] !voice(a){C4 D4 E4 F4 | G4/1} !voice(b){A3/1 | B3/1}");
    let ids = events(&e);
    retime(&mut e, ids[0], 2);
    assert!(timing(e.score()).unwrap().issues.is_empty());
    retime(&mut e, ids[2], 1);
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=4/4] !voice(a){C4/2 E4/2 ~ | E4/2 R/2} !voice(b){A3/1 | B3/1}"
    );
    assert!(timing(e.score()).unwrap().issues.is_empty());
}

#[test]
fn closing_quarter_becomes_a_tied_half_and_undo_restores_the_next_beat() {
    let mut e =
        editor(r#"[nota time=4/4] C4 R E4 F4 | !finger(2) !lyric("风") D4 R/8 G4/8 A4/2 |]"#);
    let ids = events(&e);
    let original = e.score().clone();
    let before = timing(&original).unwrap();
    retime(&mut e, ids[3], 2);
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=4/4] C4 R E4 F4 ~ | F4 R/8 G4/8 A4/2 |]"
    );
    let after = timing(e.score()).unwrap();
    assert!(after.issues.is_empty());
    for id in &ids[5..] {
        assert_eq!(after.events[id], before.events[id]);
    }
    e.undo();
    assert_eq!(e.score(), &original);
}

#[test]
fn crossing_into_silence_fills_the_bar_and_keeps_the_final_barline() {
    for ending in ["|]", "| !empty |]", "| !barRest |]", "| R/1 |]"] {
        let mut e = editor(&format!("[nota time=4/4] C4/2 E4 F4 {ending}"));
        let f = events(&e)[2];
        e.select(Selection {
            events: vec![f],
            ..Default::default()
        })
        .unwrap();
        let original = e.score().clone();
        retime(&mut e, f, 1);
        assert_eq!(
            write(e.score()).unwrap(),
            "[nota time=4/4] C4/2 E4 F4 ~ | F4/2. R |]"
        );
        assert_eq!(e.selection().events, [f]);
        assert!(timing(e.score()).unwrap().issues.is_empty());
        e.undo();
        assert_eq!(e.score(), &original);
    }
}

#[test]
fn dotted_chord_continues_across_meter_change_without_overwriting_the_whole_next_beat() {
    let mut e = editor("[nota time=4/4] C4/2 E4 <F4 A4> | !toTime(3/4) D4 E4 F4");
    let chord = events(&e)[2];
    e.apply(Command::SetDuration {
        event: chord,
        duration: Duration { unit: 4, dots: 1 },
    })
    .unwrap();
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=4/4] C4/2 E4 <F4~ A4~> | !toTime(3/4) <F4 A4>/8 R/8 E4 F4"
    );
    assert!(timing(e.score()).unwrap().issues.is_empty());
}

#[test]
fn extending_over_multiple_bars_never_partly_overwrites_a_protected_passage() {
    let mut e = editor("[nota time=2/4] C4 D4 | E4 F4 | !hidden R A4");
    let d = events(&e)[1];
    let original = e.score().clone();
    assert!(e
        .apply(Command::SetDuration {
            event: d,
            duration: Duration { unit: 1, dots: 0 }
        })
        .is_err());
    assert_eq!(e.score(), &original);
    assert!(!e.can_undo());
    let mut e = editor("[nota time=2/4] C4 D4 | E4 F4 | G4 A4");
    let d = events(&e)[1];
    retime(&mut e, d, 1);
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=2/4] C4 D4 ~ | D4/2 ~ | D4 A4"
    );
    assert!(timing(e.score()).unwrap().issues.is_empty());
}

#[test]
fn batch_lengthening_can_cover_a_new_tie_in_the_same_undo_step() {
    let mut e = editor("[nota time=4/4] C4 D4 E4 F4 | G4 A4 B4 C5");
    let original = e.score().clone();
    let ids = events(&e);
    let commands = [ids[3], ids[2]]
        .into_iter()
        .map(|event| Command::SetDuration {
            event,
            duration: Duration { unit: 2, dots: 0 },
        })
        .collect();
    e.apply(Command::Batch { commands }).unwrap();
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=4/4] C4 D4 E4/2 | F4 A4 B4 C5"
    );
    assert!(timing(e.score()).unwrap().issues.is_empty());
    e.undo();
    assert_eq!(e.score(), &original);
}

#[test]
fn overwritten_attack_removes_its_outgoing_tie() {
    let mut e = editor("[nota time=4/4] C4/8 D4/2.~ D4/8");
    let ids = events(&e);
    retime(&mut e, ids[0], 4);
    let times = timing(e.score()).unwrap();
    assert!(times.issues.is_empty());
    assert_eq!(
        times.events[&ids[2]].start,
        Some(Fraction::new(7, 8).unwrap())
    );
    assert_eq!(write(e.score()).unwrap().matches(" ~ ").count(), 0);
}

#[test]
fn lengthening_uses_only_the_required_time_from_adjacent_events() {
    for (source, index, expected) in [
        ("C4/8 R/16 R D4", 0, "C4 R/8. D4"),
        ("C4/8 R/16 D4 R/8", 0, "C4 R/8. R/8"),
        ("C4/8 X/8 D4", 0, "C4 D4"),
        ("C4/8 !tremolo(2){D4 F4} G4", 0, "C4 R/8 G4"),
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

#[test]
fn entry_crosses_the_bar_and_replaces_the_rest_of_the_cut_note_with_silence() {
    for (source, expected) in [
        ("C4 D4 E4 | G4/2 A4 B4 |]", "C4 D4 E4 F4 ~ | F4 R A4 B4 |]"),
        (
            "C4 D4 E4 R | G4/2 A4 B4 |]",
            "C4 D4 E4 F4 ~ | F4 R A4 B4 |]",
        ),
        ("C4 D4 E4 |]", "C4 D4 E4 F4 ~ | F4 R/2. |]"),
    ] {
        let mut e = editor(&format!("[nota time=4/4] {source}"));
        let original = e.score().clone();
        let after = events(&e)[2];
        let result = e
            .apply(Command::Insert {
                at: Position {
                    after: Some(after),
                    overwrite: true,
                    ..Default::default()
                },
                input: chord('F', 2),
            })
            .unwrap();
        assert_eq!(
            write(e.score()).unwrap(),
            format!("[nota time=4/4] {expected}")
        );
        assert_eq!(result.selection.events, [events(&e)[4]]);
        assert!(timing(e.score()).unwrap().issues.is_empty());
        assert!(e.undo());
        assert_eq!(e.score(), &original);
        assert!(!e.can_undo());
    }
}

#[test]
fn writing_a_second_voice_completes_the_first_and_continues_both() {
    let mut e = editor("[nota time=4/4] !voice(a){C5/2 |]} !voice(b){C4 D4 E4}");
    let after = events(&e)[3];
    e.apply(Command::Insert {
        at: Position {
            after: Some(after),
            overwrite: true,
            ..Default::default()
        },
        input: chord('F', 2),
    })
    .unwrap();
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=4/4] !voice(a){C5/2 R/2 | !barRest |]} !voice(b){C4 D4 E4 F4 ~ | F4 R/2.}"
    );
    assert!(timing(e.score()).unwrap().issues.is_empty());
}
