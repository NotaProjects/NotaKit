mod common;
use common::*;
use nota_edit::*;
use nota_score::*;
use nota_script::write;

#[test]
fn tied_identical_notes_keep_distinct_targets() {
    let mut e = editor("<C4~ C4~> <C4 C4>");
    let ids = events(&e);
    let idx = music(&e).index().unwrap();
    let left = idx.events[&ids[0]].event.notes();
    let right = idx.events[&ids[1]].event.notes();
    let expected = MarkKind::Tie {
        from: left[1].id,
        to: right[1].id,
    };
    e.apply(Command::DeleteNote { note: left[0].id }).unwrap();
    assert_eq!(music(&e).marks[0].kind, expected);
    let source = write(e.score()).unwrap();
    let loaded = editor(&source);
    let seq = events(&loaded);
    let idx = music(&loaded).index().unwrap();
    let MarkKind::Tie { to, .. } = music(&loaded).marks[0].kind else {
        panic!()
    };
    assert_eq!(idx.notes[&to], (seq[1], 1));
    let out = e
        .apply(Command::Insert {
            at: Position {
                after: Some(ids[0]),
                ..Default::default()
            },
            input: chord('D', 4),
        })
        .unwrap();
    assert!(music(&e).marks.is_empty());
    assert!(!out.warnings.is_empty());
    e.undo();
    assert_eq!(music(&e).marks[0].kind, expected);
}

#[test]
fn deleting_notes_keeps_text_and_navigation_but_not_articulations() {
    let mut e = editor("!segno C4 !sfz !text(\"慢\") D4 | E4 !ds");
    let ids = events(&e);
    e.apply(Command::DeleteEvents {
        events: ids[..2].to_vec(),
    })
    .unwrap();
    assert_eq!(music(&e).marks.len(), 3);
    let s = write(e.score()).unwrap();
    assert!(s.contains("!at(1/4){!text(\"慢\")}"));
    assert!(s.contains("!empty"));
    let target = music(&e)
        .marks
        .iter()
        .find(|m| matches!(&m.kind,MarkKind::Navigation{name,..} if name=="segno"))
        .unwrap()
        .id;
    assert!(e
        .apply(Command::DeleteMark {
            mark: target,
            cascade: false
        })
        .is_err());
    e.apply(Command::DeleteMark {
        mark: target,
        cascade: true,
    })
    .unwrap();
    assert_eq!(music(&e).marks.len(), 1);
    e.undo();
    assert_eq!(write(e.score()).unwrap(), s);
}

#[test]
fn deleting_lower_staff_keeps_cross_staff_events_and_global_tempo() {
    let mut e = editor(
        "!group(brace){!staff(u,treble){!onStaff(l){C4 E4}} !staff(l,bass){G3 !tempo(80) C3}}",
    );
    let original = e.score().clone();
    let staff = music(&e).parts[0].staves[1].id;
    e.apply(Command::DeleteStaff { staff }).unwrap();
    let m = music(&e);
    assert!(m.staff_groups.is_empty());
    assert!(m
        .index()
        .unwrap()
        .events
        .values()
        .all(|e| e.event.staff.is_none()));
    let MarkKind::Point {
        scope: Scope::Global,
        anchor: Anchor::Fixed(_, beat),
        ..
    } = m.marks[0].kind
    else {
        panic!()
    };
    assert_eq!(beat, Fraction::new(1, 4).unwrap());
    assert!(e
        .apply(Command::DeleteStaff {
            staff: m.parts[0].staves[0].id
        })
        .is_err());
    e.undo();
    assert_eq!(e.score(), &original);
}

#[test]
fn replacing_main_note_clears_graces_and_their_references_only_when_needed() {
    let mut e = editor("!grace{!finger(2) D4/16} C4");
    let main = events(&e)[1];
    e.apply(Command::Replace {
        event: main,
        input: chord('F', 4),
    })
    .unwrap();
    let before = e.score().clone();
    assert_eq!(events(&e).len(), 2);
    let out = e
        .apply(Command::Replace {
            event: main,
            input: Input {
                kind: InputKind::Rest,
                duration: Some(Duration { unit: 4, dots: 0 }),
            },
        })
        .unwrap();
    assert!(!out.warnings.is_empty());
    assert_eq!(write(e.score()).unwrap(), "R");
    e.undo();
    assert_eq!(e.score(), &before);
}

#[test]
fn copied_ranges_have_independent_ids_and_do_not_connect_to_the_original() {
    let mut e = editor("!slur{!finger(1) C4~ C4 E4} F4");
    let original = write(e.score()).unwrap();
    let seq = events(&e);
    e.apply(Command::CopyRange {
        start: seq[0],
        end: seq[2],
        at: Position::default(),
    })
    .unwrap();
    let copied = events(&e);
    assert_eq!(music(&e).marks.len(), 6);
    e.apply(Command::DeleteEvents {
        events: seq[..3].to_vec(),
    })
    .unwrap();
    assert_eq!(events(&e), copied[3..]);
    assert_eq!(music(&e).marks.len(), 3);
    assert_eq!(write(e.score()).unwrap(), original);
}

#[test]
fn moving_to_a_voice_preserves_positions_and_whole_ranges() {
    let mut e = editor("!voice(a){C4 !slur{!p D4 E4} F4} !voice(b){!empty}");
    let voice = music(&e).parts[0].voices[1].id;
    let ids = events(&e);
    let before = timing(e.score()).unwrap();
    e.apply(Command::MoveToVoice {
        start: ids[1],
        end: ids[2],
        voice,
    })
    .unwrap();
    let after = timing(e.score()).unwrap();
    for id in &ids {
        assert_eq!(before.events[id].start, after.events[id].start);
    }
    let s = write(e.score()).unwrap();
    assert!(s.contains("!slur{!p D4 E4}"), "{s}");
}

#[test]
fn transposing_both_ends_in_one_operation_preserves_the_tie() {
    let mut e = editor("C4 ~ C4");
    let commands = music(&e)
        .index()
        .unwrap()
        .notes
        .keys()
        .map(|&note| Command::SetPitch {
            note,
            pitch: Pitch {
                step: 'D',
                alter: 0,
                octave: 4,
            },
        })
        .collect();
    e.apply(Command::Batch { commands }).unwrap();
    assert_eq!(write(e.score()).unwrap(), "D4 ~ D4");
    e.undo();
    assert!(!e.can_undo());
}

#[test]
fn copying_a_whole_tuplet_to_another_staff_preserves_ratio_and_pedal() {
    let mut e =
        editor("!staff(u,treble){!triplet{!pedal C4/8 D4/8 E4/8 !pedalUp}} !staff(l,bass){!empty}");
    let seq = events(&e);
    let voice = music(&e).parts[1].voices[0].id;
    let cmd = Command::CopyRange {
        start: seq[0],
        end: seq[2],
        at: Position {
            voice: Some(voice),
            ..Default::default()
        },
    };
    e.apply_checked(cmd, |s| write(s).map(drop)).unwrap();
    let out = write(e.score()).unwrap();
    assert_eq!(out.matches("!pedalUp").count(), 2);
    let loaded = editor(&out);
    let time = timing(loaded.score()).unwrap();
    assert_eq!(time.tuplets.len(), 2);
    for v in music(&loaded).voices() {
        assert_eq!(
            time.total(music(&loaded).measures[0].id, v.id),
            Some(Fraction::new(1, 4).unwrap())
        );
    }
}

#[test]
fn rhythm_endpoints_survive_edits_and_script_roundtrip() {
    for name in ["slur", "phrase"] {
        let mut e = editor(&format!("!{name}{{C4 X D4 X}}"));
        let ids = events(&e);
        e.apply(Command::DeleteEvents {
            events: vec![ids[0]],
        })
        .unwrap();
        let source = write(e.score()).unwrap();
        assert!(source.contains(&format!("!{name}{{X D4 X}}")), "{source}");
        assert_eq!(music(&editor(&source)).marks.len(), 1);
        assert!(nota_script::parse(&format!("!{name}{{X R}}")).is_err());
        assert!(nota_script::parse(&format!("!{name}{{X}}")).is_err());
    }
    assert!(nota_script::parse("!glissando{X C4}").is_err());
    assert!(nota_script::parse("X~ X").is_err());
}
