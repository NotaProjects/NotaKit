use nota_score::*;

fn f(num: u64, den: u64) -> Fraction {
    Fraction::new(num, den).unwrap()
}
fn tone(id: u32, unit: u16, dots: u8) -> Event {
    let note = Note {
        id: NoteId(id + 100),
        pitch: Pitch {
            step: 'G',
            octave: 4,
            alter: 0,
        },
        accidental: Accidental::Auto,
        head: Notehead::Normal,
    };
    Event::new(
        EventId(id),
        EventKind::Chord(vec![note]),
        Some(Duration { unit, dots }),
    )
}
fn note(id: u32, unit: u16) -> Node {
    Node::Event(tone(id, unit, 0))
}
fn tuplet(id: u32, actual: u16, normal: u16, unit: u16, children: Vec<Node>) -> Node {
    Node::Tuplet(Tuplet {
        id: GroupId(id),
        actual,
        normal,
        unit,
        children,
        bracket: None,
    })
}
fn part(notes: Vec<Node>) -> NotaScore {
    let mut score = NotaScore::default();
    let music = score.music_mut().unwrap();
    let mut bar = Measure::new(MeasureId(4));
    bar.voices.insert(music.parts[0].voices[0].id, notes);
    music.measures.push(bar);
    music.boundaries = vec![Boundary::new(BoundaryId(5)), Boundary::new(BoundaryId(6))];
    score
}

#[test]
fn exact_math_cancels_before_narrowing_and_rejects_invalid_time() {
    let n = u64::MAX;
    assert_eq!(f(n, n - 1).checked_mul(f(n - 1, n)).unwrap(), Fraction::ONE);
    assert_eq!(f(n, n - 1).checked_add(f(n - 2, n - 1)).unwrap(), f(2, 1));
    assert!(f(n, n - 1) > f(n - 1, n));
    assert!(f(1, n).checked_add(f(1, n - 1)).is_err());
    assert!(f(n, 1).checked_add(Fraction::ONE).is_err());
    assert!(f(1, 3).checked_sub(f(1, 2)).is_err());
    assert!(Fraction::ONE.checked_div(Fraction::ZERO).is_err());
    assert!(serde_json::from_str::<Fraction>(r#"{"num":1,"den":0}"#).is_err());
    assert_eq!(
        serde_json::from_str::<Fraction>(r#"{"num":15,"den":20}"#).unwrap(),
        f(3, 4)
    );
    assert!(Duration { unit: 3, dots: 0 }.value().is_err());
    assert!(Duration { unit: 8, dots: 3 }.value().is_err());
    assert_eq!(Duration { unit: 128, dots: 2 }.value().unwrap(), f(7, 512));
}

#[test]
fn tuplets_keep_the_explicit_base_and_report_written_deficits() {
    let cases = [
        (vec![8], 3, 2, 8, 8, f(1, 4), f(1, 12)),
        (vec![4], 3, 2, 4, 4, f(1, 2), f(1, 6)),
        (vec![4], 3, 2, 4, 8, f(1, 8), f(1, 6)),
        (vec![16, 16], 5, 4, 16, 16, f(3, 16), f(1, 10)),
        (vec![8, 16, 16], 3, 2, 8, 8, f(1, 8), f(1, 6)),
        (vec![16, 16, 8, 8], 3, 2, 8, 8, Fraction::ZERO, f(1, 4)),
        (vec![8, 16, 16, 8], 3, 2, 8, 8, Fraction::ZERO, f(1, 4)),
    ];
    for (units, a, n, inferred, unit, missing, length) in cases {
        let children: Vec<_> = units
            .iter()
            .enumerate()
            .map(|(i, &d)| note(10 + i as u32, d))
            .collect();
        assert_eq!(infer_unit(a, &children).unwrap(), inferred);
        let score = part(vec![tuplet(20, a, n, unit, children)]);
        let t = timing(&score).unwrap();
        assert_eq!(t.total(MeasureId(4), VoiceId(2)), Some(length));
        let group = &t.tuplets[&GroupId(20)];
        assert_eq!(group.target.checked_sub(group.written).unwrap(), missing);
        if missing != Fraction::ZERO {
            assert_eq!(t.issues[0].kind, TimeIssueKind::IncompleteTuplet);
            assert_eq!(t.issues[0].difference, Some(missing));
        } else {
            assert!(t.issues.is_empty());
        }
    }
    let children = vec![Node::Event(tone(10, 4, 1))];
    assert_eq!(infer_unit(3, &children).unwrap(), 4);
    let dotted = timing(&part(vec![tuplet(20, 3, 2, 4, children)])).unwrap();
    assert_eq!(dotted.issues[0].difference, Some(f(3, 8)));
    let four = (10..14).map(|i| note(i, 8)).collect();
    let excess = timing(&part(vec![tuplet(20, 3, 2, 8, four)])).unwrap();
    assert_eq!(excess.issues[0].kind, TimeIssueKind::ExcessTuplet);
    assert_eq!(excess.issues[0].difference, Some(f(1, 8)));
}

#[test]
fn nested_groups_scale_once_and_graces_take_no_time() {
    let mut head = tone(10, 16, 0);
    head.before.push(tone(15, 32, 0));
    head.after.push(tone(16, 32, 0));
    let child = tuplet(
        20,
        3,
        2,
        16,
        vec![Node::Event(head), note(11, 16), note(12, 16)],
    );
    let children = vec![child, note(13, 8), note(14, 8)];
    assert_eq!(infer_unit(3, &children).unwrap(), 8);
    let t = timing(&part(vec![tuplet(21, 3, 2, 8, children)])).unwrap();
    assert!(t.issues.is_empty());
    assert_eq!(t.tuplets[&GroupId(21)].written, f(3, 8));
    assert_eq!(t.events[&EventId(15)].length, Some(Fraction::ZERO));
    assert_eq!(t.events[&EventId(16)].start, Some(f(1, 36)));
    assert_eq!(t.events[&EventId(13)].start, Some(f(1, 12)));
    assert_eq!(t.total(MeasureId(4), VoiceId(2)), Some(f(1, 4)));
}

#[test]
fn tremolo_is_one_duration_even_inside_a_tuplet() {
    let tremolo = Node::Tremolo(Tremolo {
        id: GroupId(25),
        strokes: 3,
        events: [tone(10, 2, 0), tone(11, 2, 0)],
    });
    let t = timing(&part(vec![tuplet(20, 3, 2, 4, vec![tremolo, note(12, 4)])])).unwrap();
    assert!(t.issues.is_empty());
    assert_eq!(t.events[&EventId(11)].start, Some(f(1, 6)));
    assert_eq!(t.events[&EventId(12)].start, Some(f(1, 3)));
    assert_eq!(t.total(MeasureId(4), VoiceId(2)), Some(f(1, 2)));
}

#[test]
fn overflow_in_accumulated_positions_reports_the_measure() {
    let items = [65521, 65519, 65497, 65479, 65449]
        .into_iter()
        .enumerate()
        .map(|(i, a)| tuplet(20 + i as u32, a, 1, 4, vec![note(10 + i as u32, 4)]))
        .collect();
    let error = timing(&part(items)).unwrap_err();
    assert!(error.contains("第 1 小节") && error.contains("超出精确表示范围"));
}
