use nota_score::*;
use TimeIssueKind::*;

const V: VoiceId = VoiceId(2);
const W: VoiceId = VoiceId(4);
fn f(num: u64, den: u64) -> Fraction {
    Fraction::new(num, den).unwrap()
}
fn bar(n: u32) -> MeasureId {
    MeasureId(10 + n)
}
fn fixed(groups: &[u16], unit: u16) -> Meter {
    Meter::Fixed {
        groups: groups.to_vec(),
        unit,
    }
}
fn event(i: u32, kind: EventKind, duration: Option<Duration>) -> Node {
    Node::Event(Event::new(EventId(100 + i), kind, duration))
}
fn rest(i: u32, unit: u16, dots: u8) -> Node {
    event(i, EventKind::Rest, Some(Duration { unit, dots }))
}
fn score(meter: Meter, bars: Vec<Vec<Node>>) -> NotaScore {
    let mut score = NotaScore::default();
    let music = score.music_mut().unwrap();
    music.meter = meter;
    music.parts[0].voices.push(Voice {
        instrument: None,
        id: W,
        staff: StaffId(1),
        name: "b".into(),
    });
    for (i, items) in bars.into_iter().enumerate() {
        let mut m = Measure::new(bar(i as u32));
        m.voices.insert(V, items);
        music.measures.push(m);
    }
    music.boundaries = (0..=music.measures.len())
        .map(|i| Boundary::new(BoundaryId(30 + i as u32)))
        .collect();
    score
}

#[test]
fn compound_beat_repeat_obeys_group_boundaries() {
    let mut s = score(
        fixed(&[6], 8),
        vec![
            vec![rest(1, 4, 1), event(2, EventKind::RepeatBeat, None)],
            vec![rest(3, 4, 1), event(4, EventKind::RepeatBeat, None)],
            vec![rest(5, 8, 0), event(6, EventKind::RepeatBeat, None)],
        ],
    );
    s.music_mut().unwrap().measures[1].meter = Some(fixed(&[3, 2], 8));
    let t = timing(&s).unwrap();
    assert_eq!(t.events[&EventId(102)].length, Some(f(3, 8)));
    assert_eq!(t.events[&EventId(104)].length, Some(f(2, 8)));
    assert_eq!(t.total(bar(1), V), Some(f(5, 8)));
    assert!(!t.issues.iter().any(|v| v.measure == bar(0)));
    assert!(t
        .issues
        .iter()
        .any(|v| v.measure == bar(1) && v.kind == MismatchedRepeat));
    assert!(t
        .issues
        .iter()
        .any(|v| v.measure == bar(2) && v.kind == OffBeat));
}

#[test]
fn free_meter_borrows_only_independent_positive_lengths() {
    let mut s = score(
        Meter::Free,
        vec![
            vec![event(1, EventKind::BarRest, None)],
            vec![event(2, EventKind::BlankBar, None)],
            vec![event(3, EventKind::RepeatBar, None)],
            vec![event(4, EventKind::RepeatBeat, None), rest(5, 4, 0)],
        ],
    );
    let m = s.music_mut().unwrap();
    m.measures[0]
        .voices
        .insert(W, vec![event(6, EventKind::BlankBar, None)]);
    m.measures[1].voices.insert(W, vec![rest(7, 4, 1)]);
    m.measures[2].voices.insert(W, vec![rest(8, 4, 0)]);
    let t = timing(&s).unwrap();
    assert_eq!(t.total(bar(0), V), None);
    assert_eq!(t.total(bar(0), W), None);
    assert_eq!(t.capacity(bar(1)), None);
    assert_eq!(t.total(bar(1), V), Some(f(3, 8)));
    assert_eq!(t.total(bar(2), V), Some(f(3, 8)));
    assert!(t
        .issues
        .iter()
        .any(|v| v.measure == bar(2) && v.kind == MismatchedRepeat));
    assert_eq!(t.events[&EventId(105)].start, None);
    assert_eq!(t.total(bar(3), V), None);
}

#[test]
fn repeat_bars_tracks_each_source_without_splitting() {
    let mut s = score(
        Meter::None,
        vec![
            vec![rest(1, 4, 0)],
            vec![rest(2, 8, 0)],
            vec![event(3, EventKind::RepeatBar, None)],
            vec![event(4, EventKind::RepeatBar, None)],
        ],
    );
    s.music_mut().unwrap().groups.push(BarGroup {
        id: GroupId(58),
        kind: BarGroupKind::RepeatBars,
        voice: V,
        start: bar(2),
        end: bar(3),
    });
    let t = timing(&s).unwrap();
    assert_eq!(t.total(bar(2), V), Some(f(1, 4)));
    assert_eq!(t.total(bar(3), V), Some(f(1, 8)));
}

#[test]
fn pickup_complements_repeat_end_only_when_marked() {
    let mut s = score(
        fixed(&[4], 4),
        vec![
            vec![rest(1, 4, 0)],
            vec![rest(2, 1, 0)],
            vec![rest(3, 2, 1)],
            vec![rest(4, 1, 0)],
        ],
    );
    s.music_mut().unwrap().boundaries[3].line = Barline::Repeat {
        start: false,
        end: Some(2),
    };
    assert_eq!(timing(&s).unwrap().issues.len(), 2);
    s.music_mut().unwrap().measures[0].pickup = true;
    assert!(timing(&s).unwrap().issues.is_empty());
    s.music_mut().unwrap().measures[2].meter = Some(fixed(&[2], 2));
    assert_eq!(timing(&s).unwrap().issues.len(), 2);
}

#[test]
fn separate_lane_diagnostics_and_outside_fixed_position() {
    let mut s = score(
        fixed(&[4], 4),
        vec![vec![event(1, EventKind::RepeatBar, None)], vec![]],
    );
    let m = s.music_mut().unwrap();
    m.measures[1]
        .voices
        .insert(W, vec![rest(2, 1, 0), rest(3, 1, 0)]);
    m.marks.push(Mark {
        id: MarkId(80),
        kind: MarkKind::Point {
            scope: Scope::Voice(W),
            anchor: Anchor::Fixed(bar(1), f(5, 4)),
            name: "text".into(),
            args: vec!["慢".into()],
        },
    });
    let t = timing(&s).unwrap();
    assert_eq!(t.total(bar(0), V), Some(Fraction::ONE));
    assert!(t
        .issues
        .iter()
        .any(|v| v.kind == MissingSource && v.event == Some(EventId(101))));
    assert!(t
        .issues
        .iter()
        .any(|v| v.kind == OutsideMeasure && v.mark == Some(MarkId(80))));
    assert!(t
        .issues
        .iter()
        .any(|v| v.kind == Underfull && v.voice == Some(V)));
    assert!(t
        .issues
        .iter()
        .any(|v| v.kind == Overfull && v.voice == Some(W)));
}

#[test]
fn repeat_chain_tracks_the_original_source_even_across_a_meter_change() {
    let mut s = score(
        fixed(&[4], 4),
        vec![
            vec![rest(1, 1, 0)],
            vec![event(2, EventKind::RepeatBar, None)],
            vec![event(3, EventKind::RepeatBar, None)],
        ],
    );
    let m = s.music_mut().unwrap();
    m.measures[1].meter = Some(fixed(&[3], 4));
    m.measures[2].meter = Some(Meter::Free);
    let t = timing(&s).unwrap();
    assert_eq!(t.total(bar(1), V), Some(f(3, 4)));
    assert_eq!(t.total(bar(2), V), Some(f(1, 1)));
    assert_eq!(t.issues[0].kind, MismatchedRepeat);
    s.music_mut().unwrap().measures[0].voices.insert(V, vec![]);
    let t = timing(&s).unwrap();
    assert_eq!(t.total(bar(2), V), None);
    assert_eq!(
        t.issues.iter().filter(|i| i.kind == MissingSource).count(),
        2
    );
}

#[test]
fn consecutive_beat_repeats_need_a_real_source_even_across_a_barline() {
    let mut s = score(
        fixed(&[2], 4),
        vec![
            vec![
                event(1, EventKind::RepeatBeat, None),
                event(2, EventKind::RepeatBeat, None),
            ],
            vec![event(3, EventKind::RepeatBeat, None), rest(4, 4, 0)],
        ],
    );
    let issues = timing(&s).unwrap().issues;
    assert_eq!(issues.iter().filter(|i| i.kind == MissingSource).count(), 3);
    s.music_mut().unwrap().measures[0]
        .voices
        .get_mut(&V)
        .unwrap()[0] = rest(1, 4, 0);
    assert!(timing(&s).unwrap().issues.is_empty());
}
