mod support;
use nota_scene::scene::{
    index::{page_hits_geom, Hit},
    svg::page_svg,
    IdentityKind,
};
use nota_score::{timing, NotaScore};
use nota_script::parse;

fn draw(score: &NotaScore, view: &str, kind: IdentityKind) -> (String, Vec<Hit>) {
    support::with_env(|env| {
        let (pages, _) =
            nota_layout::layout(score, &timing(score).unwrap(), view, 320., env).unwrap();
        let svg = page_svg(&pages[0]);
        assert!(!svg.contains("NaN") && !svg.contains("Infinity"), "{view}");
        let hits = page_hits_geom(&pages[0], env)
            .0
            .into_iter()
            .filter(|h| h.id.as_ref().is_some_and(|id| id.kind == kind))
            .collect();
        (svg, hits)
    })
}

#[test]
fn chord_heads_follow_note_id_even_when_not_written_lowest_first() {
    let score = parse("<G4 C4 E4> D4").unwrap();
    let index = score.music().unwrap().index().unwrap();
    let chord = index.events[&index.sequence[0]].event;
    let mut expected = chord.notes().iter().map(|n| n.id.0).collect::<Vec<_>>();
    expected.sort();
    for view in ["staff", "mixed", "original"] {
        let (_, hits) = draw(&score, view, IdentityKind::Note);
        for hit in &hits {
            let Some(heads) = hit.data.as_ref().and_then(|d| d.get("heads")?.as_array()) else {
                continue;
            };
            let matrix = hit.m.as_ref().unwrap();
            let ink = hit.ink.unwrap();
            for head in heads {
                let p = matrix.map_point(head["x"].as_f64().unwrap(), head["y"].as_f64().unwrap());
                assert!(
                    p.x >= ink.left && p.x <= ink.right && p.y >= ink.top && p.y <= ink.bottom,
                    "{view} {p:?} {hit:?}"
                );
            }
        }
        let mut ids: Vec<_> = hits
            .iter()
            .filter_map(|h| h.data.as_ref()?.get("heads")?.as_array())
            .find(|a| a.len() == 3)
            .unwrap_or_else(|| panic!("{view} {hits:?}"))
            .iter()
            .map(|item| item["id"].as_u64().unwrap() as u32)
            .collect();
        ids.sort();
        assert_eq!(ids, expected);
        if view == "mixed" {
            let mut ids: Vec<_> = hits
                .iter()
                .filter_map(|h| h.data.as_ref()?.get("noteId")?.as_u64().map(|v| v as u32))
                .collect();
            ids.retain(|id| expected.contains(id));
            ids.sort_unstable();
            assert_eq!(ids, expected, "对照简谱的每个数字都要可单独命中");
        }
    }
}

#[test]
fn empty_measure_can_be_selected_but_skip_and_end_space_cannot() {
    let score=parse(r#"[nota time=4/4] !at(1/4){!text("慢")} !empty !space(8mm) | !skip/4 _/4 E4 F4 !space(5mm)"#).unwrap();
    let music = score.music().unwrap();
    let first = music.measures[0].id.0;
    let voice = music.voices().next().unwrap().id.0;
    let events = music.index().unwrap().sequence;
    for view in ["staff", "mixed", "original"] {
        let (svg, hits) = draw(&score, view, IdentityKind::Note);
        assert!(svg.contains("慢"), "{view} {svg}");
        let ids: Vec<_> = hits.iter().filter_map(|h| h.id.as_ref()?.id).collect();
        assert!(ids.contains(&first), "{view} {hits:?}");
        assert!(!ids.contains(&events[0].0), "{view} {hits:?}");
        assert!(ids.contains(&events[1].0), "{view} {hits:?}");
        assert!(
            !music.marks.iter().any(|m| ids.contains(&m.id.0)),
            "{view} {hits:?}"
        );
        let mark = hits
            .iter()
            .find(|h| h.id.as_ref().unwrap().id == Some(first))
            .unwrap();
        assert!(mark.ink.is_some());
        let d = mark.data.as_ref().unwrap();
        assert_eq!(d["measureId"], first);
        assert_eq!(d["voiceId"], voice);
    }
}

#[test]
fn independent_marks_keep_their_own_id_and_geometry() {
    let score=parse(r#"[nota time=4/4] !segno !at(1/4){!text("慢")} !at(1/2){!mf} !at(3/4){!tempo(80)} C4 D4 E4 F4 !fine | !empty !dsAlFine"#).unwrap();
    for view in ["staff", "mixed", "original"] {
        let (_, hits) = draw(&score, view, IdentityKind::Annotation);
        let ids: Vec<_> = hits
            .iter()
            .filter_map(|h| h.data.as_ref()?.get("markId")?.as_u64())
            .collect();
        for mark in &score.music().unwrap().marks {
            assert!(
                ids.contains(&(mark.id.0 as u64)),
                "{view} missing {mark:?}, saw {ids:?}"
            );
            assert!(
                hits.iter()
                    .any(|h| h.id.as_ref().unwrap().id == Some(mark.id.0) && h.ink.is_some()),
                "{view}"
            );
        }
    }
}

#[test]
fn numeric_accidentals_show_the_deviation_from_the_key_in_both_views() {
    let score = parse("[nota key=G] F4 Fn4 F#4 !courtesy F#4").unwrap();
    for view in ["original", "mixed"] {
        let (svg, _) = draw(&score, view, IdentityKind::Note);
        assert_eq!(svg.matches('\u{ed60}').count(), 2, "{view} flat");
        assert_eq!(svg.matches('\u{ed61}').count(), 2, "{view} natural");
        assert_eq!(svg.matches('\u{ed62}').count(), 0, "{view} sharp");
    }
}

#[test]
fn unrepresentable_quarter_position_reports_a_layout_error() {
    let score =
        parse(r#"[nota time=free] !at(9223372036854775807/1){!text("慢")} !empty"#).unwrap();
    let time = timing(&score).unwrap();
    support::with_env(|env| {
        for view in ["staff", "mixed"] {
            let error = nota_layout::layout(&score, &time, view, 320., env)
                .err()
                .expect("超限拍位");
            assert!(error.contains("精确表示范围"), "{error}");
        }
    });
}
