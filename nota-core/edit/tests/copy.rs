use nota_edit::*;
use nota_script::{parse, write};

fn copy(session: &mut EditorSession, from: usize, to: usize, after: bool) -> Result<(), String> {
    let sequence = session.score().music()?.index()?.sequence;
    let end = sequence[to];
    let cmd = Command::CopyRange {
        start: sequence[from],
        end,
        at: Position {
            after: after.then_some(end),
            ..Default::default()
        },
    };
    session.apply_checked(cmd, |s| write(s).map(drop)).map(drop)
}

#[test]
fn duplicate_complete_bars_with_ties_and_final_bar() {
    let mut session = EditorSession::new(parse("C4 ~ | C4 |]").unwrap()).unwrap();
    let old = session.score().clone();
    copy(&mut session, 0, 1, true).unwrap();
    assert_eq!(write(session.score()).unwrap(), "C4 ~ | C4 | C4 ~ | C4 |]");
    let music = session.score().music().unwrap();
    assert_eq!(
        session.selection().events,
        music.index().unwrap().sequence[2..]
    );
    session.undo();
    assert_eq!(session.score(), &old);
}

#[test]
fn partial_selection_preserves_original_suffix_and_nested_group() {
    let mut session =
        EditorSession::new(parse("C4 !triplet{D4/8 E4/8 F4/8} | G4 A4 | B4").unwrap()).unwrap();
    let old = session.score().music().unwrap().index().unwrap().sequence;
    copy(&mut session, 1, 4, false).unwrap();
    let current = session.score().music().unwrap().index().unwrap().sequence;
    assert_eq!(&old[5..], &current[9..]);
    let src = write(session.score()).unwrap();
    assert_eq!(
        src,
        "C4 !triplet{D4/8 E4/8 F4/8} | G4 !triplet{D4/8 E4/8 F4/8} | G4 A4 | B4"
    );
}

#[test]
fn multirest_copies_all_real_measures_and_rejects_a_partial_group() {
    let mut session = EditorSession::new(parse("C4 | !multiRest(3) | D4").unwrap()).unwrap();
    assert!(copy(&mut session, 0, 2, true).is_err());
    copy(&mut session, 1, 3, true).unwrap();
    assert_eq!(
        write(session.score()).unwrap(),
        "C4 | !multiRest(3) | !multiRest(3) | D4"
    );
    assert_eq!(session.score().music().unwrap().measures.len(), 8);
}

#[test]
fn unsupported_boundaries_do_not_change_the_original_or_history() {
    for src in [
        "C4 :| D4",
        "C4 | !toTime(2/4) D4",
        "C4 | D4 | !repeatBar",
        "C4 | D4 !dc",
    ] {
        let mut session = EditorSession::new(parse(src).unwrap()).unwrap();
        let old = session.score().clone();
        assert!(copy(&mut session, 0, 1, true).is_err(), "{src}");
        assert_eq!(session.score(), &old);
        assert!(!session.can_undo());
    }
}
