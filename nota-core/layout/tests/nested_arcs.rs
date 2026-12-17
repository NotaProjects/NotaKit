mod support;
use nota_scene::scene::{index::page_hits_geom, IdentityKind};
use nota_score::{timing, MarkKind};

#[test]
fn coincident_phrase_and_slur_keep_separate_curves_and_source_ids() {
    let score = nota_script::parse(
        r#"!allegro !tempo(96) !mf !figures("6","4") !phrase{!slur{!finger(5) <G4 C4 E4> D4 E4 F4}}"#,
    ).unwrap();
    let marks = &score.music().unwrap().marks;
    let time = timing(&score).unwrap();
    support::with_env(|env| {
        for view in ["staff", "mixed", "original"] {
            let (pages, _) = nota_layout::layout(&score, &time, view, 320., env).unwrap();
            let hits = page_hits_geom(&pages[0], env).0;
            let arcs = |name: &str| {
                let id = marks
                    .iter()
                    .find(|m| {
                        matches!(&m.kind,
                    MarkKind::Range { name: key, .. } if key == name)
                    })
                    .unwrap()
                    .id;
                let mut y = hits
                    .iter()
                    .filter(|h| {
                        h.id.as_ref().is_some_and(|t| t.kind == IdentityKind::Slur)
                            && h.data.as_ref().and_then(|d| d.get("markId")?.as_u64())
                                == Some(id.0.into())
                    })
                    .map(|h| h.ink.unwrap().top)
                    .collect::<Vec<_>>();
                y.sort_by(f64::total_cmp);
                y
            };
            let (phrase, slur) = (arcs("phrase"), arcs("slur"));
            assert_eq!(phrase.len(), if view == "mixed" { 2 } else { 1 }, "{view}");
            assert_eq!(slur.len(), phrase.len(), "{view}");
            for (a, b) in phrase.iter().zip(&slur) {
                assert!((a - b).abs() > 2., "{view}: {a}, {b}");
            }
        }
    });
}
