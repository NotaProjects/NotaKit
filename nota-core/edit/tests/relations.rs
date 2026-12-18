use nota_edit::*;
use nota_score::*;
use nota_script::{parse, write};

fn open(source: &str) -> EditorSession {
    EditorSession::new(parse(source).unwrap()).unwrap()
}
fn relation(intent: Relation) -> Command {
    Command::Relation { intent }
}

#[test]
fn tie_only_the_selected_chord_note_over_a_barline() {
    let mut e = open("[nota time=1/4] <C4 E4> | <D4 E4>");
    let m = e.score().music().unwrap();
    let idx = m.index().unwrap();
    let event = idx.sequence[0];
    let from = idx.events[&event].event.notes()[1].id;
    let to = idx.events[&idx.sequence[1]].event.notes()[1].id;
    let original = e.score().clone();
    assert!(e
        .apply(relation(Relation::Tie { event, note: None }))
        .is_err());
    assert_eq!(&original, e.score());
    assert!(!e.can_undo());
    e.apply(relation(Relation::Tie {
        event,
        note: Some(from),
    }))
    .unwrap();
    assert_eq!(
        e.score().music().unwrap().marks[0].kind,
        MarkKind::Tie { from, to }
    );
    let timeline = performance::build(e.score()).unwrap();
    assert_eq!(timeline.notes.len(), 3);
    assert_eq!(timeline.notes.iter().filter(|n| n.pitch == 64).count(), 1);
    e.undo();
    assert_eq!(&original, e.score());
}

#[test]
fn jump_matches_label_and_missing_target_is_atomic() {
    let mut e = open("C4 | !segno(A) D4 | E4");
    let measure = e.score().music().unwrap().measures[2].id;
    let jump = |label: &str| {
        relation(Relation::Navigation {
            measure,
            name: "ds".into(),
            args: vec![label.into()],
        })
    };
    let original = e.score().clone();
    assert!(e.apply(jump("B")).is_err());
    assert_eq!(e.score(), &original);
    assert!(!e.can_undo());
    e.apply(jump("A")).unwrap();
    assert_eq!(play_order(e.score()).unwrap(), vec![1, 2, 3, 2, 3]);
}

#[test]
fn direct_and_clipboard_copy_both_reject_dangling_links() {
    for source in ["!slur{C4 D4}", "C4 ~ C4", "!lyric(\"风\"){C4 D4}"] {
        let mut e = open(source);
        let m = e.score().music().unwrap();
        let start = m.index().unwrap().sequence[0];
        let selection = CopySelection {
            events: vec![start],
            measure: None,
            measures_only: false,
            lane: false,
        };
        assert!(selection.export(m).is_err());
        let original = e.score().clone();
        assert!(e
            .apply(Command::CopyRange {
                start,
                end: start,
                at: Position::default()
            })
            .is_err());
        assert_eq!(e.score(), &original);
        assert!(!e.can_undo());
    }
}

#[test]
fn editing_last_member_expands_group_once_and_undo_restores_references() {
    let mut e = open("[nota time=1/4] C4 | D4 | !repeatBars(2) | F4");
    let original = e.score().clone();
    let m = original.music().unwrap();
    let ids: Vec<_> = m.measures.iter().map(|b| b.id).collect();
    for (i, action, count) in [
        (0, MeasureAction::Before, 0),
        (1, MeasureAction::After, 1),
        (2, MeasureAction::After, 1),
        (3, MeasureAction::After, 0),
        (3, MeasureAction::Delete, 1),
        (4, MeasureAction::Delete, 0),
    ] {
        assert_eq!(
            preview_measure(m, ids[i], action).unwrap().affected.len(),
            count
        )
    }
    let edit = |policy| Command::EditMeasure {
        measure: ids[3],
        action: MeasureAction::Delete,
        voice: None,
        policy,
    };
    assert!(e.apply(edit(Some(RepeatPolicy::Relative))).is_err());
    assert!(!e.can_undo());
    e.apply(edit(Some(RepeatPolicy::Expand))).unwrap();
    assert_eq!(
        write(e.score()).unwrap(),
        "[nota time=1/4] C4 | D4 | C4 | F4"
    );
    assert_eq!(
        performance::build(e.score())
            .unwrap()
            .notes
            .iter()
            .map(|n| n.pitch)
            .collect::<Vec<_>>(),
        vec![60, 62, 60, 65]
    );
    e.undo();
    assert_eq!(&original, e.score());
    assert!(!e.can_undo());
}
