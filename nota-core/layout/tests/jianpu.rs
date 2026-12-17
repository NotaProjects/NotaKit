mod support;
use nota_scene::scene::{
    index::{page_hits_geom, Hit},
    IdentityKind,
};
use nota_script::parse;

fn draw(source: &str, kind: IdentityKind) -> Vec<Hit> {
    let score = parse(source).unwrap();
    let time = nota_score::timing(&score).unwrap();
    support::with_env(|env| {
        let (pages, _) = nota_layout::layout(&score, &time, "original", 420., env).unwrap();
        pages
            .iter()
            .flat_map(|p| page_hits_geom(p, env).0)
            .filter(|h| h.id.as_ref().is_some_and(|t| t.kind == kind))
            .collect()
    })
}

#[test]
fn sparse_measures_wrap_before_the_digits_crowd_together() {
    let source = format!("[nota time=2/4] {}", vec!["C5 D5"; 16].join(" | "));
    let rows = draw(&source, IdentityKind::System);
    assert!(rows.len() > 1);

    // 同样两拍，密集的变奏需要更多空间，主题仍应留出可辨认的拍间距。
    let src = "[nota time=2/4] C5 D5 | C5/16 D5/16 E5/16 F5/16 G5/16 F5/16 E5/16 D5/16";
    let notes = draw(src, IdentityKind::Note);
    let x = |i: usize| notes[i].ink.unwrap().left;
    let quarter = x(1) - x(0);
    let sixteenth = (x(9) - x(2)) / 7.;
    assert!(quarter > sixteenth && quarter < 4. * sixteenth);
}

#[test]
fn rest_digits_share_an_event_and_barlines_keep_their_measure() {
    let src = "[nota time=4/4] R/1 | !empty | R/2";
    let score = parse(src).unwrap();
    let music = score.music().unwrap();
    let ids = music.index().unwrap().sequence;
    let notes = draw(src, IdentityKind::Note);
    let expected = [
        ids[0].0,
        ids[0].0,
        ids[0].0,
        ids[0].0,
        music.measures[1].id.0,
        ids[1].0,
        ids[1].0,
    ];
    assert_eq!(
        notes
            .iter()
            .map(|h| h.id.as_ref().unwrap().id.unwrap())
            .collect::<Vec<_>>(),
        expected
    );
    let bars = draw(src, IdentityKind::Barline);
    assert_eq!(
        bars.iter()
            .map(|h| h.id.as_ref().unwrap().measure.unwrap())
            .collect::<Vec<_>>(),
        [0, 1, 2]
    );
}

#[test]
fn fixed_marks_use_beats_inside_sustained_notes() {
    let x = ["0", "1/4", "1/2", "3/4"].map(|at| {
        let src = format!(r#"[nota time=4/4] !at({at}){{!text("慢")}} C4/2 G4/2"#);
        let labels = draw(&src, IdentityKind::Annotation);
        assert_eq!(labels.len(), 1);
        labels[0].ink.unwrap().left
    });
    assert!(x.windows(2).all(|p| p[0] < p[1]), "{x:?}");
}

#[test]
fn a_local_bracket_does_not_inflate_unrelated_rows() {
    let gap = |start: &str| {
        let src = format!(
            "[nota time=4/4] {start} E4 F4 | !lineBreak E4 F4 G4 A4 | !lineBreak G4 G4 G4 G4"
        );
        let rows = draw(&src, IdentityKind::System);
        assert_eq!(rows.len(), 3);
        rows[2].ink.unwrap().top - rows[1].ink.unwrap().top
    };
    assert!((gap("!bracket{C4 D4}") - gap("C4 D4")).abs() < 1e-6);
}

#[test]
fn short_dividers_follow_melody_and_dense_chords_extend_the_whole_row() {
    let heights = |src: &str| {
        draw(src, IdentityKind::Barline)
            .into_iter()
            .map(|h| h.ink.unwrap().height())
            .collect::<Vec<_>>()
    };
    let ordinary = heights("C4 D4 | E4 F4");
    let occasional = heights("C4 <C4 E4 G4> | E4 F4");
    assert_eq!(ordinary.len(), 2);
    assert_eq!(occasional.len(), 2);
    assert!(ordinary
        .iter()
        .zip(&occasional)
        .all(|(a, b)| (a - b).abs() < 1e-6));
    let dense = heights("<C4 E4 G4> <G3 B3> | D4 <C4 E4 G4 C5>");
    assert_eq!(dense.len(), 2);
    assert!(dense[0] > ordinary[0] && (dense[0] - dense[1]).abs() < 1e-6);
}

#[test]
fn all_three_lanes_share_the_same_beat_even_after_tuplets() {
    let src="[nota time=2/4] !voice(a){!tuplet(5,4){C4/16 D4/16 E4/16 F4/16 G4/16} B4} !voice(b){C5 D5} !voice(c){E5/2}";
    let score = parse(src).unwrap();
    let music = score.music().unwrap();
    let idx = music.index().unwrap();
    let notes = draw(src, IdentityKind::Note);
    assert_eq!(notes.len(), 9);
    let id = |i: usize| {
        notes
            .iter()
            .find(|h| h.id.as_ref().unwrap().id == Some(idx.sequence[i].0))
            .unwrap()
            .ink
            .unwrap()
    };
    let center = |i| (id(i).left + id(i).right) / 2.;
    assert!((center(5) - center(7)).abs() < 1e-6);
    assert!(id(0).bottom < id(6).top && id(6).bottom < id(8).top);
}

#[test]
fn two_note_tremolo_keeps_its_actual_duration() {
    let src = "!tremolo(3){C4/2 G4/2}";
    assert!(draw(src, IdentityKind::Sustain).is_empty());
    assert_eq!(draw(src, IdentityKind::Note).len(), 2);
}

#[test]
fn a_meter_change_at_the_break_prints_once_and_does_not_shift_the_second_voice() {
    let src = "[nota time=4/4] !voice(a){C4/1 | !lineBreak !toTime(3/4) D4 E4 F4} !voice(b){G4/1 | G4 A4 B4}";
    let score = parse(src).unwrap();
    let time = nota_score::timing(&score).unwrap();
    support::with_env(|env| {
        let (pages, _) = nota_layout::layout(&score, &time, "original", 420., env).unwrap();
        let svg = nota_scene::scene::svg::page_svg(&pages[0]);
        assert_eq!(svg.matches("nk-time-1").count(), 1);
    });
    let notes = draw(src, IdentityKind::Note);
    assert_eq!(notes.len(), 8);
    let center = |i: usize| {
        let rect = notes[i].ink.unwrap();
        (rect.left + rect.right) / 2.
    };
    assert!((center(2) - center(5)).abs() < 1e-6);
}

#[test]
fn barlines_connect_only_their_staff_group_and_close_cross_staff_rows() {
    let bars = |music: &str| draw(music, IdentityKind::Barline);
    let pair = "!staff(up,treble){C4 D4} !staff(down,bass){G3/2}";
    let grouped = format!("[nota time=2/4] !group(brace){{{pair}}}");
    let independent = bars(pair);
    assert_eq!(independent.len(), 2);
    let connected = bars(&grouped);
    assert_eq!(connected.len(), 1);
    assert!(connected[0].ink.unwrap().height() > independent[0].ink.unwrap().height() * 2.);
    let score = parse(&grouped).unwrap();
    support::with_env(|env| {
        let (pages, _) = nota_layout::layout(
            &score,
            &nota_score::timing(&score).unwrap(),
            "original",
            420.,
            env,
        )
        .unwrap();
        let svg = nota_scene::scene::svg::page_svg(&pages[0]);
        assert!(svg.contains('\u{e000}'));
    });
    let cross = "[nota time=4/4] !staff(u,treble){C5/1} !staff(l,bass){G3 !onStaff(u){C4 E4} G3}";
    let lines = bars(cross);
    assert!(draw(cross, IdentityKind::Note).iter().all(|note| {
        let rect = note.ink.unwrap();
        lines.iter().any(|line| {
            let bar = line.ink.unwrap();
            bar.left > rect.right && bar.top < rect.bottom && bar.bottom > rect.top
        })
    }));
}

#[test]
fn numbered_answer_areas_start_at_their_own_bar_and_reach_the_margin() {
    let src = r#"[nota time=2/4] C4/8 D4/8 E4/8 F4/8 | !label("①") _ | !label("②") _ | !lineBreak !label("③") _ | !label("④") _ |]"#;
    let areas = draw(src, IdentityKind::Note);
    let labels = draw(src, IdentityKind::Annotation);
    let bars = draw(src, IdentityKind::Barline);
    let systems = draw(src, IdentityKind::System);
    assert_eq!(labels.len(), 4);
    assert_eq!(areas.len(), 8);
    assert_eq!(systems.len(), 2);
    assert_eq!(bars.len(), 5);
    let edge = |i: usize| systems[i].ink.unwrap().right;
    assert!(edge(0) > 418. && (edge(1) - edge(0)).abs() < 1.);
    for row in [&areas[4..6], &areas[6..]] {
        assert!((row[0].ink.unwrap().width() - row[1].ink.unwrap().width()).abs() < 1.);
    }
    for (label, area) in labels.iter().zip(&areas[4..]) {
        let left = area.ink.unwrap().left;
        assert!((label.ink.unwrap().left - left).abs() < 8.);
    }
}

#[test]
fn paper_space_keeps_its_width_on_scaled_rows_and_on_split_rests() {
    for line_gap in ["1.75", "2.5"] {
        let measure = |space: &str| {
            let src = format!("[nota time=4/4,lineGap={line_gap}mm] C4 D4 {space} R/2");
            let notes = draw(&src, IdentityKind::Note);
            let shift = |i: usize| notes[i].ink.unwrap().left - notes[1].ink.unwrap().left;
            [shift(2), shift(3)]
        };
        let natural = measure("");
        let spaced = measure("!space(20mm)");
        for (a, b) in natural.into_iter().zip(spaced) {
            let mm = (b - a) * (line_gap.parse::<f64>().unwrap() / 1.75) * 25.4 / 72.;
            assert!(
                (mm - 20.).abs() < 0.01,
                "{line_gap}: {natural:?} {spaced:?} {mm}"
            );
        }
    }
}

#[test]
fn line_modes_preserve_manual_breaks_and_round_trip() {
    let bars = "C4 D4 | E4 F4 | G4 A4 | !lineBreak G4 F4 | E4 D4 | C4/2";
    for view in ["jianpu","staff","mixed"] {
        for (mode, count) in [("auto",2),("phrase",2),("2",4)] {
            let src = format!("[nota view={view},time=2/4,width=180mm,lines={mode}] {bars}");
            let score = parse(&src).unwrap();
            let written = nota_script::write(&score).unwrap();
            assert_eq!(parse(&written).unwrap().print, score.print);
            assert_eq!(draw(&written, IdentityKind::System).len(), count, "{src}");
        }
    }
    assert!(parse("[nota lines=0] C4").is_err());
}

#[test]
fn a_new_section_starts_a_line_even_when_both_phrases_fit() {
    let music = "C4 D4 | E4/2 | !text(\"间奏\") F4 G4 | A4/2";
    for (mode, count) in [("", 2), (",lines=auto", 1), (",lines=phrase", 2)] {
        let src = format!("[nota view=jianpu,time=2/4,width=180mm{mode}] {music}");
        assert_eq!(draw(&src,IdentityKind::System).len(),count);
    }
}
