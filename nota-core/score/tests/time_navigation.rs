use nota_score::*;

fn score(n: u32) -> NotaScore {
    let mut s = NotaScore::default();
    let music = s.music_mut().unwrap();
    music.measures = (1..=n)
        .map(|i| {
            let mut m = Measure::new(MeasureId(10 + i));
            m.voices.insert(VoiceId(2), vec![]);
            m
        })
        .collect();
    music.boundaries = (0..=n).map(|i| Boundary::new(BoundaryId(30 + i))).collect();
    s
}
fn repeat(start: bool, end: Option<u16>) -> Barline {
    Barline::Repeat { start, end }
}
fn nav(id: u32, name: &str, anchor: Anchor, target: Option<MarkId>, coda: Option<MarkId>) -> Mark {
    Mark {
        id: MarkId(id),
        kind: MarkKind::Navigation {
            anchor,
            name: name.into(),
            label: None,
            target,
            coda,
        },
    }
}
#[test]
fn nested_and_adjacent_repeats() {
    let mut s = score(4);
    let m = s.music_mut().unwrap();
    m.boundaries[0].line = repeat(true, None);
    m.boundaries[1].line = repeat(true, None);
    m.boundaries[2].line = repeat(false, Some(2));
    m.boundaries[3].line = repeat(true, Some(2));
    m.boundaries[4].line = repeat(false, Some(3));
    assert_eq!(play_order(&s).unwrap(), [1, 2, 2, 3, 1, 2, 2, 3, 4, 4, 4]);
}
#[test]
fn endings_and_dc_al_fine_take_final_ending_on_return() {
    let mut s = score(4);
    let m = s.music_mut().unwrap();
    m.boundaries[2].line = repeat(false, Some(2));
    for i in 1..=2 {
        m.marks.push(Mark {
            id: MarkId(51 + i),
            kind: MarkKind::Ending {
                start: BoundaryId(30 + i),
                end: BoundaryId(31 + i),
                passes: vec![i as u16],
            },
        });
    }
    m.marks.push(nav(
        60,
        "fine",
        Anchor::Fixed(MeasureId(13), Fraction::new(1, 2).unwrap()),
        None,
        None,
    ));
    m.marks
        .push(nav(61, "dcAlFine", Anchor::End(MeasureId(14)), None, None));
    assert_eq!(play_order(&s).unwrap(), [1, 2, 1, 3, 4, 1, 3]);
    assert!(timing(&s).unwrap().issues.is_empty());
    s.music_mut().unwrap().marks.remove(0);
    assert_eq!(
        timing(&s).unwrap().issues[0].kind,
        TimeIssueKind::MissingPass
    );
}
#[test]
fn ds_al_coda_jumps_by_id_and_only_on_the_return() {
    let mut s = score(5);
    s.music_mut().unwrap().marks = vec![
        nav(50, "segno", Anchor::Start(MeasureId(12)), None, None),
        nav(
            51,
            "toCoda",
            Anchor::End(MeasureId(13)),
            None,
            Some(MarkId(53)),
        ),
        nav(
            52,
            "dsAlCoda",
            Anchor::End(MeasureId(14)),
            Some(MarkId(50)),
            Some(MarkId(53)),
        ),
        nav(53, "coda", Anchor::Start(MeasureId(15)), None, None),
    ];
    assert_eq!(play_order(&s).unwrap(), [1, 2, 3, 4, 2, 3, 5]);
}

fn ending(id: u32, bar: u32, passes: &[u16]) -> Mark {
    Mark {
        id: MarkId(id),
        kind: MarkKind::Ending {
            start: BoundaryId(30 + bar),
            end: BoundaryId(31 + bar),
            passes: passes.to_vec(),
        },
    }
}

#[test]
fn alternate_endings_can_continue_to_more_passes_after_the_repeat_line() {
    let mut s = score(4);
    let m = s.music_mut().unwrap();
    m.boundaries[0].line = repeat(true, None);
    m.boundaries[2].line = repeat(false, Some(3));
    m.marks = vec![
        ending(100, 1, &[1]),
        ending(101, 2, &[2]),
        ending(102, 3, &[3]),
    ];
    assert_eq!(play_order(&s).unwrap(), [1, 2, 1, 3, 1, 4]);
    assert!(timing(&s).unwrap().issues.is_empty());

    let m = s.music_mut().unwrap();
    m.boundaries[2].line = repeat(false, Some(4));
    m.marks = vec![ending(100, 1, &[1, 3]), ending(101, 2, &[2, 4])];
    assert_eq!(play_order(&s).unwrap(), [1, 2, 1, 3, 1, 2, 1, 3, 4]);
    assert!(timing(&s).unwrap().issues.is_empty());
}

#[test]
fn nested_last_ending_can_share_boundary_with_outer_repeat() {
    let mut s = score(4);
    let m = s.music_mut().unwrap();
    m.boundaries[0].line = repeat(true, None);
    m.boundaries[1].line = repeat(true, None);
    m.boundaries[3].line = repeat(false, Some(2));
    m.boundaries[4].line = repeat(false, Some(2));
    m.marks = vec![ending(100, 2, &[1]), ending(101, 3, &[2])];
    assert_eq!(play_order(&s).unwrap(), [1, 2, 3, 2, 4, 1, 2, 3, 2, 4]);
    assert!(timing(&s).unwrap().issues.is_empty());
}

#[test]
fn missing_fine_or_matching_to_coda_is_editable_and_reported() {
    let mut s = score(3);
    s.music_mut().unwrap().marks = vec![
        nav(51, "dcAlFine", Anchor::End(MeasureId(11)), None, None),
        nav(
            52,
            "dcAlCoda",
            Anchor::End(MeasureId(12)),
            None,
            Some(MarkId(53)),
        ),
        nav(53, "coda", Anchor::Start(MeasureId(13)), None, None),
    ];
    s.validate().unwrap();
    let issues = timing(&s).unwrap().issues;
    assert_eq!(issues.len(), 2);
    assert!(issues
        .iter()
        .all(|i| i.kind == TimeIssueKind::MissingDirective));
    assert_eq!(issues[0].mark, Some(MarkId(51)));
    assert_eq!(issues[1].mark, Some(MarkId(52)));
}
