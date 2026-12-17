use nota_score::*;
use nota_script::{equivalent, parse, write, write_with_header};

fn canonical(source: &str) -> String {
    let score = parse(source).unwrap_or_else(|e| panic!("{source} — {e}"));
    let text = write(&score).unwrap_or_else(|e| panic!("{source} — {e}"));
    let reopened = parse(&text).unwrap_or_else(|e| panic!("{text} — {e}"));
    assert_eq!(write(&reopened).unwrap(), text, "{source}");
    assert_eq!(play_order(&score), play_order(&reopened), "{source}");
    text
}

#[test]
fn noteheads_keep_individual_pitches_and_ties() {
    let text = "!head(x) !head(diamond,note=2) <C4~ F#4>/8 <C4 G4> X";
    assert_eq!(canonical(text), text);
    for bad in [
        "!head(x) X",
        "!head(x,note=2) C4",
        "!head(unknown) C4",
        "!head(x) !head(plus) C4",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn text_and_external_positions() {
    assert_eq!(canonical("C4/4 D4\r\n G4"), "C4 D4 G4");
    assert_eq!(
        write_with_header(&parse("[nota] C4").unwrap(), true).unwrap(),
        "[nota] C4"
    );
    assert!(equivalent("C4 \t G4 | E4", "C4\r\nG4|E4"));
    assert!(!equivalent("C4 G4", "C4G4"));
    assert!(!equivalent("C4", "C4/4"));
    assert!(!equivalent(r#"!text("a b") C4"#, r#"!text("a  b") C4"#));
    let text = r#"!text("𝄞 \"|}!\\",below) C4"#;
    assert_eq!(canonical(text), text);
    let bad = parse(&format!("{text}\r\n  R4")).unwrap_err();
    assert_eq!(
        (bad.line, bad.column, bad.offset),
        (2, 3, text.encode_utf16().count() + 4)
    );
    assert!(bad.message.contains("R/4"));
    let bad = parse(&format!("C4\r{text} R4")).unwrap_err();
    assert_eq!((bad.line, bad.column), (2, text.chars().count() + 2));
}

#[test]
fn chords_and_attachments() {
    for text in [
        "C4 ~(2) <C4 C4>",
        "<C4~ C4~> <C4 C4>",
        "<C4~(2) C4~(1)> <C4 C4>",
        "!finger(3,note=2) !courtesy(note=2) <Fn4 E4 G4>/4.",
        "!grace{D4/16} !slur{C4 E4}",
        "!slur{!grace{D4/16} C4}",
        "!bracket{!circle{C4 E4}}",
        "!slur{C4 !afterGrace{D4/16}}",
        "!slur{C4 !triplet{D4/8 E4/8 F4/8} | G4}",
        "!grace{!beam{D4/16 E4/16}} !fermata F4",
        r#"!lyric("春","山") <C4 E4 G4>/2 !lyric("风","水"){A4 G4} | !lyric("","长") D4/1"#,
    ] {
        assert_eq!(canonical(text), text);
    }
    assert_eq!(canonical(r#"!accidental("n") F4"#), "Fn4");
    let s = canonical("!start(slur,a) C4 !start(cresc,b) D4 E4 !end(a) F4 !end(b)");
    assert!(s.contains("!start("));
}

#[test]
fn exact_timing_and_navigation() {
    for text in [
        "[nota time=4/4] !pickup G4 | C5/1 | D5/2. :| E5/1 |]",
        "[nota time=6/8] C4/4. !repeatBeat",
        "[nota time=4/4] !tremolo(3){C4/2 G4/2} R/2",
        "[nota time=6/8] !tuplet(2,3){C4/8 D4/8} E4/4.",
        "[nota time=4/4] !triplet{!triplet{C4/16 D4/16 E4/16} F4/8 G4/8} !skip/4 R _/4",
        "[nota time=4/4] C4/1 | D4/1 | !repeatBars(2)",
    ] {
        let normalized = canonical(text);
        let timing = timing(&parse(&normalized).unwrap()).unwrap();
        assert!(timing.issues.is_empty(), "{text}: {:?}", timing.issues);
    }
    let explicit = "!tuplet(3,2,unit=8){C4}";
    assert_eq!(canonical(explicit), explicit);
    for (source, order) in [
        ("|: C4 | [1 G4] :| [2 C5] |]", vec![1, 2, 1, 3]),
        ("|: C4 | [1,2 G4] :| [3 C5] |]", vec![1, 2, 1, 2, 1, 3]),
        (
            "C4 | !segno(A) E4 | G4 !toCoda(B) | B4 !dsAlCoda(A,B) | !coda(B) C5",
            vec![1, 2, 3, 4, 2, 3, 5],
        ),
        ("|: C4 :|x3: D4 :|", vec![1, 1, 1, 2, 2]),
    ] {
        let text = canonical(source);
        assert_eq!(play_order(&parse(&text).unwrap()).unwrap(), order);
    }
}

#[test]
fn voices_settings_and_writing_space() {
    for text in [
        "[nota view=mixed,key=G,time=4/4,hide=(time,key),width=90mm,lineGap=2mm] G4 | !toKey(C,cancel=true) !toTime(2+3/8) !toClef(bass) G3",
        "!voice(a){!multiRest(2)} !voice(b){C4/1 || D4/1}",
        "!circle{!multiRest(2)}",
        "!group(brace){!staff(a,treble){C4} !group(bracket){!staff(b,bass){D4} !staff(c,alto){F4}} !staff(d,bass){G3}}",
        "!voice(a){!empty | !barRest} !voice(b){!absent | !skip/4 G3 A3 B3}",
        "!group(brace){!staff(upper,treble){!voice(top){C5} !voice(inner){G4}} !staff(lower,bass){!onStaff(upper){C4} G3}}",
        r#"!at(1/4){!text("慢")} !empty !space(20mm) | !pageBreak C4 D4 E4 F4 !space(20mm) |]"#,
        "!symbol(segno) !symbol(quarterRest)",
        "[nota width=90mm,lineGap=2mm]",
        "[nota] [1 !empty] :| [2 D4/1]",
    ]{assert_eq!(canonical(text),text);}
    assert_eq!(canonical("C4 !space(20mm)\n D4"), "C4 !space(20mm) D4");
}

#[test]
fn no_silent_rewrite() {
    let mut score = parse("[nota time=4/4] C4/1 | D4/1 | !repeatBars(2)").unwrap();
    score.music_mut().unwrap().boundaries[3].line = Barline::Double;
    score.validate().unwrap();
    let reopened = parse(&canonical(&write(&score).unwrap())).unwrap();
    assert_eq!(
        reopened.music().unwrap().boundaries[3].line,
        Barline::Double
    );
    assert_eq!(reopened.music().unwrap().groups.len(), 1);
    let rests = r#"!groupBars(multiRest,2) !barRest | !barNumber("B") !hidden !barRest"#;
    assert_eq!(canonical(rests), rests);
    assert_eq!(play_order(&score).unwrap().len(), 4);
    let mut rest = parse("R").unwrap();
    let m = rest.music_mut().unwrap();
    let Node::Event(e) = &mut m.measures[0].voices.values_mut().next().unwrap()[0] else {
        panic!()
    };
    e.hidden = true;
    assert_eq!(write(&rest).unwrap(), "!hidden R");

    let mut gap = parse("!empty !space(20mm)").unwrap();
    let MarkKind::Point { scope, .. } = &mut gap.music_mut().unwrap().marks[0].kind else {
        panic!()
    };
    *scope = Scope::Global;
    assert_eq!(
        canonical(&write(&gap).unwrap()),
        "!at(end,global){!space(20mm)} !empty"
    );
}

#[test]
fn malformed_source_reports_errors() {
    for s in [
        "[N1] C4",
        "[nota version=2]",
        "[nota key=C,key=F]",
        "[nota key=Z]",
        "[1 C4]",
        "[nota] [1 ]",
        "[nota time=3/3]",
        "R2",
        "C4G4",
        "!skip",
        "!empty C4",
        "!absent",
        "!at(1/4){!space(20mm)} C4",
        "!slur{C4}",
        "!triplet{C4 | D4}",
        "!triplet{!barRest}",
        "!tremolo(3){C4 E4/8}",
        "C#4 ~ Db4",
        "C4 ~ | !empty | C4",
        "!finger(2,note=2) C4",
        "!courtesy Fn4",
        r#"!accidental("b") F#4"#,
        "!toKey(G) C4",
        "C4 !ds",
        "!fine !multiRest(2)",
        "!multiRest(2) !segno",
        "C4 !symbol(segno)",
        "!voice(a){C4 || D4} !voice(b){G4 |] C4}",
        "!voice(a){C4 | !toTime(4/4) D4} !voice(b){C4 | !toTime(3/4) D4}",
    ] {
        assert!(parse(s).is_err(), "非法写法意外通过 {s}");
    }
}

#[test]
fn imported_notation_survives_script_round_trip() {
    let text = canonical(
        r#"!part("钢琴 A"){!barNumber("12a") !hidden R !triplet(bracket=false){!lyric("Hel",position=begin) C4/8 !lyric("lo",position=end) D4/8 E4/8} | !hidden !barRest}"#,
    );
    let score = parse(&text).unwrap();
    let music = score.music().unwrap();
    assert_eq!(music.parts[0].name, "钢琴 A");
    assert_eq!(music.measures[0].number.as_deref(), Some("12a"));
    for bar in &music.measures {
        assert!(matches!(&bar.voices.values().next().unwrap()[0], Node::Event(e) if e.hidden));
    }
    assert!(
        matches!(&music.measures[0].voices.values().next().unwrap()[1], Node::Tuplet(t) if t.bracket == Some(false))
    );
    let positions = music
        .marks
        .iter()
        .filter_map(|m| match &m.kind {
            MarkKind::Lyric { position, .. } => position.as_deref(),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(positions, ["begin", "end"]);
    for bad in [
        "!hidden C4",
        "!hidden !hidden R",
        "!triplet(bracket=maybe){C4}",
        r#"!lyric("a",position=x) C4"#,
        r#"!group(brace,1,3) !part("P"){C4}"#,
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn part_ownership_and_crossing_verses() {
    let text = canonical(
        r#"!group(bracket,1,2,3) !part("独唱"){!staff("Voice A",treble){!lyric("春",until=a) C4 !lyric("风",verse=2,position=single,until=b) D4 E4 !end(a) F4 !end(b)}} !part("钢琴"){!staff("",treble){!onStaff(index=3){C4}} !staff("",bass){C3}}"#,
    );
    let score = parse(&text).unwrap();
    let m = score.music().unwrap();
    assert_eq!(m.parts.len(), 2);
    assert_eq!(m.parts[1].staves.len(), 2);
    assert_eq!(m.staff_groups[0].staves.len(), 3);
    let notes = &m.measures[0].voices[&m.parts[0].voices[0].id];
    let event = |i: usize| match &notes[i] {
        Node::Event(e) => e.id,
        _ => panic!(),
    };
    for (verse, first, last) in [(1, 0, 2), (2, 1, 3)] {
        assert!(m.marks.iter().any(|mark| matches!(mark.kind, MarkKind::Lyric { verse:v,start,end:Some(end),.. } if v==verse && start==event(first) && end==event(last))));
    }
    assert!(
        matches!(&m.measures[0].voices[&m.parts[1].voices[0].id][0], Node::Event(e) if e.staff==Some(m.parts[1].staves[1].id))
    );
}

#[test]
fn explicit_scopes_and_groups_round_trip() {
    for text in [
        r#"!at(start,global){!text("起")} !at(1/4,global){!mf} C4 !at(after,global){!breath}"#,
        r#"!staff(a,treble){!at(before,staff=2){!mf} C4} !staff(b,bass){!noVoice}"#,
        r#"!slur("a,b","上"){C4 D4}"#,
        r#"!groupBars(multiRest,3) !barRest | !mf !barRest | !barRest"#,
        "!voice(a){C4} !voice(a){D4}",
    ] {
        assert_eq!(canonical(text), text);
    }
}

#[test]
fn score_export_preserves_unmetered_bars_and_imported_text() {
    let mut score = parse(r#"!finger(3) C4 | !space(10mm) D4"#).unwrap();
    score.print.width = Some("1e2mm".into());
    let m = score.music_mut().unwrap();
    m.measures[1].meter = Some(Meter::None);
    for mark in &mut m.marks {
        match &mut mark.kind {
            MarkKind::Finger { text, .. } => *text = "1-3".into(),
            MarkKind::Point { name, args, .. } if name == "space" => args[0] = "1e1mm".into(),
            _ => (),
        }
    }
    let reopened = parse(&write(&score).unwrap()).unwrap();
    assert_eq!(reopened.print.width, score.print.width);
    let m = reopened.music().unwrap();
    assert_eq!(m.measures[1].meter, Some(Meter::None));
    assert!(m.marks.iter().any(|mark| matches!(&mark.kind,
        MarkKind::Finger { text, .. } if text == "1-3")));
    assert!(m.marks.iter().any(|mark| matches!(&mark.kind,
        MarkKind::Point { name, args, .. } if name == "space" && args == &["1e1mm"])));

    let mut symbols = parse("!symbol(segno)").unwrap();
    let Body::Symbols(items) = &mut symbols.body else {
        panic!("expected a symbol score")
    };
    items[0].args[0] = "imported symbol".into();
    let reopened = parse(&write(&symbols).unwrap()).unwrap();
    let Body::Symbols(items) = reopened.body else {
        panic!("expected a symbol score")
    };
    assert_eq!(items[0].args, ["imported symbol"]);
}

#[test]
fn score_export_preserves_navigation_with_partially_named_targets() {
    let score = parse("!segno(A) C4 | !coda(B) D4 | E4 !dsAlCoda(A,B)").unwrap();
    for (unnamed, other_name) in [("segno", "尾声 B"), ("coda", "*")] {
        let mut score = score.clone();
        for mark in &mut score.music_mut().unwrap().marks {
            if let MarkKind::Navigation { name, label, .. } = &mut mark.kind {
                if matches!(name.as_str(), "segno" | "coda") {
                    *label = (name != unnamed).then(|| other_name.into());
                }
            }
        }
        let reopened = parse(&write(&score).unwrap()).unwrap();
        let marks = &reopened.music().unwrap().marks;
        let (segno, coda) = marks
            .iter()
            .find_map(|mark| match &mark.kind {
                MarkKind::Navigation {
                    name, target, coda, ..
                } if name == "dsAlCoda" => Some((target.unwrap(), coda.unwrap())),
                _ => None,
            })
            .unwrap();
        for (id, expected) in [(segno, "segno"), (coda, "coda")] {
            let dest = marks.iter().find(|m| m.id == id).unwrap();
            assert!(
                matches!(&dest.kind, MarkKind::Navigation { name, label, .. }
                if name == expected && label.as_deref() == (expected != unnamed).then_some(other_name))
            );
        }
    }
}

#[test]
fn score_export_preserves_voice_order_and_marks_on_staves_without_voices() {
    let mut score = parse("!part(\"合奏\"){!staff(upper,treble){!voice(a){C4} !voice(c){D4}} !staff(lower,bass){!voice(b){E4}} !staff(cue,bass){!noVoice}}").unwrap();
    let id = score.ids().alloc();
    let m = score.music_mut().unwrap();
    m.parts[0].voices.swap(1, 2);
    m.marks.push(Mark {
        id,
        kind: MarkKind::Point {
            scope: Scope::Staff(m.parts[0].staves[2].id),
            anchor: Anchor::Start(m.measures[0].id),
            name: "text".into(),
            args: vec!["低音提示".into()],
        },
    });
    let reopened = parse(&write(&score).unwrap()).unwrap();
    let m = reopened.music().unwrap();
    assert_eq!(
        m.parts[0]
            .voices
            .iter()
            .map(|v| v.name.as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "c"]
    );
    assert!(m.marks.iter().any(|mark| matches!(&mark.kind,
        MarkKind::Point { scope: Scope::Staff(staff), anchor: Anchor::Start(bar), name, args }
        if *staff == m.parts[0].staves[2].id && *bar == m.measures[0].id
        && name == "text" && args == &["低音提示"])));
}

#[test]
fn finger_text_cannot_select_a_different_note() {
    for source in [
        r#"!finger("note=2") C4"#,
        r#"!finger("note=2") <C4 E4>"#,
        r#"!finger("note=20",note=2) <C4 E4>"#,
    ] {
        let score = parse(&canonical(source)).unwrap();
        let music = score.music().unwrap();
        let MarkKind::Finger { note, .. } = music.marks[0].kind else {
            panic!()
        };
        let expected = usize::from(source.contains(",note=2"));
        assert_eq!(music.index().unwrap().notes[&note].1, expected);
    }
}

#[test]
fn imported_tempo_and_lyric_position_survive_export() {
    let mut score = parse(r#"!tempo(60) !lyric("春") C4"#).unwrap();
    for mark in &mut score.music_mut().unwrap().marks {
        match &mut mark.kind {
            MarkKind::Point { args, .. } => *args = vec!["060".into(), "unit=+04.".into()],
            MarkKind::Lyric { position, .. } => *position = Some("raw".into()),
            _ => unreachable!(),
        }
    }
    let reopened = parse(&write(&score).unwrap()).unwrap();
    let marks = &reopened.music().unwrap().marks;
    assert!(marks
        .iter()
        .any(|mark| matches!(&mark.kind, MarkKind::Point {name, args, ..}
        if name == "tempo" && args == &["060", "unit=+04."])));
    assert!(marks
        .iter()
        .any(|mark| matches!(&mark.kind, MarkKind::Lyric {position, ..}
        if position.as_deref() == Some("raw"))));
}
