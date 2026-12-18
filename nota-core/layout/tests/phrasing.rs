mod support;
use nota_scene::scene::{
    index::{page_hits_geom, Hit},
    IdentityKind, Node, Shape,
};
use nota_score::{timing, NotaScore};
use nota_script::parse;

fn render(score: &NotaScore, view: &str, width: f64) -> (Vec<String>, Vec<Hit>) {
    fn numbers(node: &Node, out: &mut Vec<String>) {
        if node.has_class("bar-number") {
            if let Shape::Text(t) = &node.shape {
                out.push(t.text.clone());
            }
        }
        for child in &node.k {
            numbers(child, out);
        }
    }
    support::with_env(|env| {
        let (pages, _) =
            nota_layout::layout(score, &timing(score).unwrap(), view, width, env).unwrap();
        let mut nums = vec![];
        let mut hits = vec![];
        for page in pages {
            numbers(page.root.as_ref().unwrap(), &mut nums);
            hits.extend(page_hits_geom(&page, env).0);
        }
        (nums, hits)
    })
}

#[test]
fn system_numbers_follow_resets_and_source_measures() {
    for (mode, expected) in [
        ("system", vec!["2", "9", "11"]),
        ("off", vec![]),
        ("2", vec!["1", "9", "11"]),
    ] {
        let score=parse(&format!(r#"[nota time=2/4,barNumbers={mode}] !pickup C4 | D4 E4 | !lineBreak F4 G4 | !barNumber("9") A4 B4 | C4 D4 | !lineBreak E4"#)).unwrap();
        assert_eq!(
            parse(&nota_script::write(&score).unwrap()).unwrap().print,
            score.print
        );
        for view in ["staff", "mixed", "original"] {
            assert_eq!(render(&score, view, 520.).0, expected, "{mode} {view}");
        }
    }
}

#[test]
fn a_local_bass_keeps_its_own_beat_and_only_extends_its_bar() {
    let score = parse("[nota time=2/4] !voice(a){C4 D4 | E4 F4 | G4 A4 | C4 B3} !voice(b){!skip/2 | !skip/2 | !skip/2 | G3/2}").unwrap();
    let (_, hits) = render(&score, "original", 420.);
    let heights: Vec<_> = hits
        .iter()
        .filter(|h| {
            h.id.as_ref()
                .is_some_and(|id| id.kind == IdentityKind::Barline)
        })
        .map(|h| h.ink.unwrap().height())
        .collect();
    assert!(heights.last().unwrap() > &heights[0], "{heights:?}");
}

#[test]
fn a_sustained_bass_across_a_pickup_maps_both_heads_to_the_same_note() {
    let score=parse("[nota time=3/4] !voice(a){!pickup G4/8 G4/8 | A4 G4 C5 | B4/2 G4/8 G4/8 | A4 G4 D5 | C5/2 G4/8 G4/8 | G5 E5 C5 | B4/2 F5/8 F5/8 | E5 C5 D5 | C5/2 |]} !voice(b){!pickup C3 | F3/2. | G3/2. | E3/2. | C3/2. | C3/2. | F3/2. | G3/2. | C3/2 |]}").unwrap();
    let music = score.music().unwrap();
    let index = music.index().unwrap();
    let bass = music.voices().nth(1).unwrap().id;
    for view in ["staff", "mixed", "original"] {
        let (_, hits) = render(&score, view, 300.);
        let mut systems = std::collections::BTreeMap::<_, std::collections::BTreeSet<_>>::new();
        for h in &hits {
            let Some(id) =
                h.id.as_ref()
                    .filter(|id| id.kind == IdentityKind::Note)
                    .and_then(|id| id.id)
            else {
                continue;
            };
            let event = &index.events[&nota_score::EventId(id)];
            if event.voice == bass {
                let data = h.data.as_ref().unwrap();
                assert_eq!(data["noteId"], event.event.notes()[0].id.0);
                systems.entry(id).or_default().insert(h.up);
            }
        }
        assert!(
            systems.values().any(|s| s.len() == 2),
            "{view}: {systems:?}"
        );
    }
}
