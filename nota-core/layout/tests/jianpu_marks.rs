mod support;
use nota_scene::scene::{
    index::{page_hits_geom, Hit},
    IdentityKind,
};
use nota_score::{MarkKind, NotaScore};
use nota_script::parse;

fn hits(score: &NotaScore) -> Vec<Hit> {
    let time = nota_score::timing(score).unwrap();
    support::with_env(|env| {
        let (pages, _) = nota_layout::layout(score, &time, "original", 420., env).unwrap();
        page_hits_geom(&pages[0], env).0
    })
}

#[test]
fn distant_chords_do_not_lift_a_short_expression() {
    let gap = |end| {
        let score = parse(&format!(r#"!text("慢") C4 D4 E4 {end}"#)).unwrap();
        let all = hits(&score);
        let note = all
            .iter()
            .find(|h| {
                h.id.as_ref()
                    .is_some_and(|id| id.kind == IdentityKind::Note)
            })
            .unwrap()
            .ink
            .unwrap();
        let text = all
            .iter()
            .find(|h| h.text.as_deref() == Some("慢"))
            .unwrap()
            .ink
            .unwrap();
        note.top - text.bottom
    };
    let plain = gap("F4");
    assert!(plain > 0. && (gap("<C4 E4 G4 C5>") - plain).abs() < 1e-6);
}

#[test]
fn second_voice_clears_its_own_marks_without_adding_space_above_the_system() {
    let spacing = |lower| {
        let score = parse(&format!(
            "[nota time=2/4] !voice(a){{C4 D4 | !lineBreak C4 D4}} !voice(b){{E4 F4 | {lower}}}"
        ))
        .unwrap();
        let all = hits(&score);
        let notes: Vec<_> = all
            .iter()
            .filter(|h| {
                h.id.as_ref()
                    .is_some_and(|id| id.kind == IdentityKind::Note)
            })
            .map(|h| h.ink.unwrap())
            .collect();
        assert_eq!(notes.len(), 8);
        (notes[4].top - notes[0].top, notes[6].bottom - notes[4].top)
    };
    let plain = spacing("E4 F4");
    let dense = spacing("!allegro !tempo(120) !slur{E5 F5}");
    assert!(
        (dense.0 - plain.0).abs() < 1e-6 && dense.1 > plain.1,
        "{plain:?} {dense:?}"
    );
}

#[test]
fn unison_ties_keep_their_note_pairs_on_both_sides_of_a_break() {
    for (split, n) in [("", 1), ("!lineBreak", 2)] {
        let score = parse(&format!(
            "[nota time=1/4] <C4~(2) C4~(1)> | {split} <C4 C4>"
        ))
        .unwrap();
        let all = hits(&score);
        let mut arcs = vec![];
        for mark in &score.music().unwrap().marks {
            let MarkKind::Tie { from, to } = mark.kind else {
                continue;
            };
            let mut positions = vec![];
            for hit in all.iter().filter(|h| {
                h.data
                    .as_ref()
                    .is_some_and(|d| d.get("markId").is_some_and(|id| id == mark.id.0))
            }) {
                let data = hit.data.as_ref().unwrap();
                assert_eq!(data["noteId"], from.0);
                assert_eq!(data["endNoteId"], to.0);
                positions.push(hit.ink.unwrap().top);
            }
            assert_eq!(positions.len(), n);
            arcs.push(positions);
        }
        assert_eq!(arcs.len(), 2);
        assert!(arcs[0]
            .iter()
            .zip(&arcs[1])
            .all(|(a, b)| (a - b).abs() > 1.));
    }
}

#[test]
fn chord_fingerings_keep_individual_marks_and_follow_their_note() {
    let score = parse(
        "!finger(5,note=1) !finger(1,note=2) !finger(3,note=3) !finger(2,note=2) <G4 C4 E4> D4",
    )
    .unwrap();
    let all = hits(&score);
    let notes: Vec<_> = all
        .iter()
        .filter(|h| {
            h.id.as_ref()
                .is_some_and(|id| id.kind == IdentityKind::Note)
        })
        .collect();
    let chord = notes[0];
    let heads = chord.data.as_ref().unwrap()["heads"].as_array().unwrap();
    let mut placed = Vec::new();
    for mark in &score.music().unwrap().marks {
        let MarkKind::Finger { note, text } = &mark.kind else {
            continue;
        };
        let finger = all
            .iter()
            .find(|h| {
                h.data
                    .as_ref()
                    .is_some_and(|v| v.get("markId").is_some_and(|id| id == mark.id.0))
            })
            .unwrap();
        assert_eq!(finger.data.as_ref().unwrap()["noteId"], note.0);
        assert_eq!(
            finger.data.as_ref().unwrap()["eventId"],
            chord.id.as_ref().unwrap().id.unwrap()
        );
        assert_eq!(finger.text.as_ref().unwrap(), text);
        let head = heads.iter().find(|h| h["id"] == note.0).unwrap();
        let anchor = chord
            .m
            .unwrap()
            .map_point(head["x"].as_f64().unwrap(), head["y"].as_f64().unwrap());
        let rect = finger.ink.unwrap();
        assert!((anchor.y - (rect.top + rect.bottom) * 0.5).abs() < 1e-6);
        assert!(rect.left > chord.ink.unwrap().right && rect.right < notes[1].ink.unwrap().left);
        placed.push(rect);
    }
    assert_eq!(placed.len(), 4);
    assert!(placed[1].right < placed[3].left);
}

#[test]
fn tempo_stays_above_slurs_and_dynamics_share_the_hairpin_level_before_lyrics() {
    for lyric in ["", r#"!lyric("春")"#] {
        let score = parse(&format!(
            "[nota time=4/4] !allegro !tempo(120) !f !cresc{{!slur{{{lyric} C5 D5 E5 F5}}}}"
        ))
        .unwrap();
        let all = hits(&score);
        let by_kind = |kind| {
            all.iter()
                .find(|h| h.id.as_ref().is_some_and(|id| id.kind == kind))
                .unwrap()
                .ink
                .unwrap()
        };
        let by_text = |text: &str| {
            all.iter()
                .find(|h| h.text.as_deref() == Some(text))
                .unwrap()
                .ink
                .unwrap()
        };
        let slur = by_kind(IdentityKind::Slur);
        let note = by_kind(IdentityKind::Note);
        let allegro = by_text("Allegro");
        let tempo = by_text("= 120");
        let forte = by_text("\u{e522}");
        let wedge = all
            .iter()
            .find(|h| {
                h.id.as_ref()
                    .is_some_and(|id| id.kind == IdentityKind::Annotation)
                    && h.text.is_none()
            })
            .unwrap()
            .ink
            .unwrap();
        assert!(allegro.bottom < slur.top && tempo.bottom < slur.top);
        assert!(allegro.right < tempo.left && (allegro.bottom - tempo.bottom).abs() < 1e-6);
        assert!(forte.top > note.bottom && forte.right < wedge.left);
        assert!((forte.top + forte.bottom - wedge.top - wedge.bottom).abs() < 1e-6);
        if !lyric.is_empty() {
            let syllable = by_kind(IdentityKind::Syllable);
            assert!(syllable.top > forte.bottom.max(wedge.bottom));
        }
    }
}

#[test]
fn rhythm_and_mixed_endpoints_draw_arcs_in_both_views() {
    for view in ["jianpu", "staff"] {
        for name in ["slur", "phrase"] {
            for body in ["X X", "C4 X", "X | D4"] {
                let source = format!("[nota view={view}] !{name}{{{body}}}");
                let score = parse(&source).unwrap();
                assert!(
                    hits(&score).iter().any(|h| {
                        h.id.as_ref().is_some_and(|id| id.kind == IdentityKind::Slur)
                            && h.ink.is_some()
                    }),
                    "{source}"
                );
            }
        }
    }
}
