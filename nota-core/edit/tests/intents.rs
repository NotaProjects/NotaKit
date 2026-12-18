mod common;
use common::*;
use nota_edit::{Command, EraseMode, TupletAction, WriteIntent, WriteMode};
use nota_score::*;
use nota_script::write;

#[test]
fn write_and_erase_preserve_duration_and_undo() {
    let mut session = editor("[nota time=3/4] _ | !barRest");
    let ids = events(&session);
    let command = |event, mode, step| Command::Write {
        intent: WriteIntent {
            event,
            mode,
            note: None,
            events: vec![event],
            natural: false,
            input: chord(step, 8),
        },
    };
    let original = session.score().clone();
    let write_bar = command(ids[1], WriteMode::Overwrite, 'C');
    let preview = session.preview(write_bar.clone()).unwrap();
    assert_eq!(session.score(), &original);
    assert!(!session.can_undo());
    session.apply(write_bar).unwrap();
    assert_eq!(session.score(), &preview);
    assert_eq!(write(session.score()).unwrap(), "[nota time=3/4] _ | C4/2.");
    session
        .apply(command(ids[0], WriteMode::Overwrite, 'E'))
        .unwrap();
    session
        .apply(command(ids[0], WriteMode::ToggleTone, 'G'))
        .unwrap();
    let chord_score = session.score().clone();
    let n = music(&session)
        .index()
        .unwrap()
        .event(ids[0])
        .unwrap()
        .event
        .notes()[0]
        .id;
    let erase = |note, mode| Command::Erase {
        events: vec![ids[0]],
        note,
        mode,
    };
    session.apply(erase(Some(n), EraseMode::Rest)).unwrap();
    assert_eq!(
        write(session.score()).unwrap(),
        "[nota time=3/4] G4/8 | C4/2."
    );
    assert!(session.apply(erase(Some(n), EraseMode::Rest)).is_err());
    assert!(session.undo());
    assert_eq!(session.score(), &chord_score);
    session.apply(erase(None, EraseMode::Rest)).unwrap();
    assert_eq!(
        write(session.score()).unwrap(),
        "[nota time=3/4] R/8 | C4/2."
    );
    assert!(session.apply(erase(None, EraseMode::Remove)).is_err());
    session
        .apply(Command::Erase {
            events: session.selection().events.clone(),
            note: None,
            mode: EraseMode::Remove,
        })
        .unwrap();
    assert!(session.selection().events.is_empty());
    assert_eq!(
        session.selection().measure,
        Some(music(&session).measures[0].id)
    );
    for _ in 0..5 {
        assert!(session.undo());
    }
    assert_eq!(session.score(), &original);
    assert!(!session.can_undo());
}

#[test]
fn nested_capacity_and_absorption_match_the_command() {
    for (tail, ok) in [("F4/16", true), ("F4/8", false), ("| F4/16", false)] {
        let mut session = editor(&format!(
            "!tuplet(3,2,unit=8){{!triplet{{C4/16 D4/16 E4/16}} G4/8.}} {tail}"
        ));
        let event = events(&session)[3];
        let initial = session.draft();
        let group = session
            .capabilities(&[event])
            .unwrap()
            .tuplets
            .existing
            .unwrap();
        assert_eq!(group.remaining, Fraction::new(1, 16).unwrap());
        assert_eq!(group.extend_reason.is_none(), ok);
        let cmd = Command::EditTuplet {
            events: vec![event],
            action: TupletAction::Extend { group: group.id },
        };
        assert_eq!(session.preview(cmd.clone()).is_ok(), ok);
        assert_eq!(session.draft(), initial);
        assert_eq!(session.apply(cmd).is_ok(), ok);
        if ok {
            assert_eq!(
                session
                    .capabilities(&[event])
                    .unwrap()
                    .tuplets
                    .existing
                    .unwrap()
                    .remaining,
                Fraction::ZERO
            );
            assert!(session.undo());
            assert_eq!(
                session
                    .capabilities(&[event])
                    .unwrap()
                    .tuplets
                    .existing
                    .unwrap()
                    .remaining,
                group.remaining
            );
        }
        assert_eq!(session.draft(), initial);
        assert!(!session.can_undo());
    }
}

#[test]
fn capabilities_match_actions_at_voice_and_measure_boundaries() {
    let mut session = editor("!voice(a){C4 D4 | E4 F4} !voice(b){G3 A3 | B3 C4}");
    let idx = music(&session).index().unwrap();
    let first = idx.sequence[0];
    let voice = idx.event(first).unwrap().voice;
    let lane: Vec<_> = idx
        .sequence
        .iter()
        .copied()
        .filter(|id| idx.events[id].voice == voice)
        .collect();
    let other = *idx
        .sequence
        .iter()
        .find(|id| idx.events[id].voice != voice)
        .unwrap();
    for events in [
        vec![first],
        vec![first, lane[1]],
        vec![lane[1], lane[2]],
        vec![first, other],
    ] {
        let caps = session.capabilities(&events).unwrap();
        let start = events[0];
        let end = *events.last().unwrap();
        assert_eq!(
            caps.grace.is_none(),
            session
                .preview(Command::MakeGrace {
                    start,
                    end,
                    after: false
                })
                .is_ok()
        );
        assert_eq!(
            caps.after_grace.is_none(),
            session
                .preview(Command::MakeGrace {
                    start,
                    end,
                    after: true
                })
                .is_ok()
        );
        assert_eq!(
            caps.split.is_none(),
            session
                .preview(Command::SplitVoice {
                    start,
                    end,
                    name: "melody".into(),
                    staff: None
                })
                .is_ok()
        );
        assert_eq!(caps.group_bars.is_ok(), start == lane[1] && end == lane[2]);
    }
    assert!(!session.can_undo());
    assert!(session.selection().events.is_empty());
    let bars = session.capabilities(&lane).unwrap().group_bars.unwrap();
    session
        .apply(Command::GroupBars {
            voice: bars.voice,
            start: bars.start,
            end: bars.end,
            kind: BarGroupKind::MultiRest,
        })
        .unwrap();
    assert!(session.capabilities(&lane).is_err());
    assert!(session.undo());
    assert!(session.capabilities(&lane).unwrap().group_bars.is_ok());
    assert!(session.redo());
    assert!(session.capabilities(&lane).is_err());
}
