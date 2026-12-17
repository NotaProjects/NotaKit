mod support;

use nota_scene::scene::{
    index::{page_hits_geom, Hit},
    svg::page_svg,
    IdentityKind,
};
use nota_score::timing;
use nota_script::parse;

fn draw(source: &str, view: &str) -> (String, Vec<Hit>) {
    support::with_env(|env| {
        let score = parse(source).unwrap();
        let (pages, _) =
            nota_layout::layout(&score, &timing(&score).unwrap(), view, 320., env).unwrap();
        (page_svg(&pages[0]), page_hits_geom(&pages[0], env).0)
    })
}

#[test]
fn fixed_clef_in_empty_measure_or_inside_a_sustained_note() {
    for view in ["staff", "mixed"] {
        for body in ["!empty", "C4/1"] {
            let positions = [1, 2, 3].map(|i| {
                let src = format!("[nota time=4/4] !at({i}/4){{!toClef(bass)}} {body}");
                let (svg, hits) = draw(&src, view);
                assert_eq!(svg.matches('\u{e062}').count(), 1, "{src}");
                let clef = hits
                    .iter()
                    .filter(|hit| hit.hdr == Some("signature"))
                    .filter_map(|h| h.ink)
                    .max_by(|a, b| a.left.total_cmp(&b.left))
                    .unwrap();
                clef.left
            });
            assert!(
                positions[0] < positions[1] && positions[1] < positions[2],
                "{view} {body} {positions:?}"
            );
        }
    }
}

#[test]
fn fixed_text_uses_the_entire_skip_even_when_no_head_defines_a_column() {
    for view in ["staff", "mixed"] {
        for body in ["!skip/1", "!skip/2 C4/2", "!empty", "C4/1"] {
            let positions = [1, 2, 3].map(|n| {
                let source = format!(r#"[nota time=4/4] !at({n}/4){{!text("慢")}} {body}"#);
                let (_, hits) = draw(&source, view);
                hits.iter()
                    .find(|hit| {
                        hit.id
                            .as_ref()
                            .is_some_and(|id| id.kind == IdentityKind::Annotation)
                    })
                    .unwrap()
                    .ink
                    .unwrap()
                    .left
            });
            assert!(
                positions[0] < positions[1] && positions[1] < positions[2],
                "{view} {body} {positions:?}"
            );
        }
    }
}

#[test]
fn clef_marks_survive_unknown_beats_and_changes_at_shared_barlines() {
    for source in [
        "[nota time=free] C4 !repeatBeat C4/1 !toClef(bass) B3 | !toClef(treble) E4",
        "[nota time=4/4] !at(4/4){!toClef(bass)} C4 | !toClef(treble) E4",
    ] {
        let (svg, _) = draw(source, "staff");
        assert_eq!(svg.matches('\u{e062}').count(), 1, "{source}");
        assert_eq!(svg.matches("nk-clef-mark-").count(), 2, "{source}");
    }
}

#[test]
fn fermatas_keep_their_requested_side_and_turn_is_engraved_once() {
    for view in ["staff", "mixed"] {
        let (svg, _) = draw("!fermata C4 !fermataBelow C6 !turn G4", view);
        for glyph in ['\u{e4c0}', '\u{e4c1}', '\u{e567}'] {
            assert_eq!(svg.matches(glyph).count(), 1, "{view} {glyph:?}");
        }
    }
}

#[test]
fn simultaneous_ties_with_identical_pitches_have_both_endpoints() {
    let (_, hits) = draw("<C4~(2) C4~(1)> <C4 C4>", "staff");
    let arcs = hits
        .iter()
        .filter(|h| {
            h.id.as_ref().is_some_and(|id| {
                id.kind == IdentityKind::Slur && id.id.is_some() && id.end.is_some()
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(arcs.len(), 2);
    assert_ne!(arcs[0].ink.unwrap().top, arcs[1].ink.unwrap().top);
}

#[test]
fn six_notes_in_four_keep_the_written_tuplet_number() {
    let (svg, _) = draw("!tuplet(6,4){C4/8 D4/8 E4/8 F4/8 G4/8 A4/8}", "staff");
    assert!(svg.contains('\u{e886}'), "{svg}");
}
