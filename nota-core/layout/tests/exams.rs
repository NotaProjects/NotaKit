mod support;
use nota_score::{millimeters, timing};
use nota_script::parse;
use serde_json::Value;

fn exam(source: &str, view: &str) -> Value {
    let score = parse(source).unwrap();

    let width = millimeters(score.print.width.as_ref().unwrap()).unwrap() * 72. / 25.4;
    support::with_env(|env| {
        let (pages, scale) =
            nota_layout::layout(&score, &timing(&score).unwrap(), view, width - 10., env).unwrap();
        let result = nota_engrave::render(pages, scale, env, Some(width)).unwrap();
        serde_json::to_value(result).unwrap()
    })
}

#[test]
fn two_line_numbered_exam() {
    for view in ["staff", "original"] {
        let fragment = exam(
            r#"[nota time=2/4,width=150mm,lineGap=2mm] C4/8 D4/8 E4/8 F4/8 | !label("①") _ | !label("②") _ | !lineBreak !label("③") _ | !label("④") _ |]"#,
            view,
        );
        let svg = fragment["svg"].as_str().unwrap();
        assert!(!svg.contains("NaN") && !svg.contains("Infinity"));
        for ch in ['①', '②', '③', '④'] {
            assert_eq!(svg.matches(ch).count(), 1);
        }
        let hits = fragment["hits"].as_array().unwrap();
        let all = |kind: &str| {
            hits.iter()
                .filter(|h| h["id"]["kind"] == kind)
                .cloned()
                .collect::<Vec<_>>()
        };
        let rows = all("system");
        assert_eq!(rows.len(), 2, "{rows:?}");
        let labels = all("annotation");
        assert_eq!(labels.len(), 4, "{labels:?}");
        let notes = all("note");
        assert_eq!(notes.len(), 8);
        for (label, area) in labels.iter().zip(&notes[4..]) {
            assert_eq!(label["up"], area["up"]);
            let rect = &area["ink"];
            let x = label["ink"][0].as_f64().unwrap();
            assert!(x <= rect[2].as_f64().unwrap());
            assert!(label["ink"][3].as_f64().unwrap() < rect[1].as_f64().unwrap());
        }
        assert_eq!(labels[0]["up"], labels[1]["up"]);
        assert_eq!(labels[2]["up"], labels[3]["up"]);
        assert_ne!(labels[1]["up"], labels[2]["up"]);
        let right_edge = |i: usize| rows[i]["ink"][2].as_f64().unwrap();
        if view == "staff" {
            assert!((right_edge(0) - right_edge(1)).abs() < 1e-6);
        }
        assert!(!svg.contains('\u{e4e3}'));
    }
}

#[test]
fn blank_staff_prints_only_five_lines() {
    let fragment = exam("[nota view=staff,width=90mm,lineGap=2mm]", "staff");
    let svg = fragment["svg"].as_str().unwrap();
    assert_eq!(svg.matches("<line").count(), 5, "{svg}");
    assert!(!svg.contains("<text") && !svg.contains("<path"), "{svg}");
    let width = svg
        .split("width=\"")
        .nth(1)
        .unwrap()
        .split("pt")
        .next()
        .unwrap()
        .parse::<f64>()
        .unwrap();
    assert!((width * 25.4 / 72. - 90.).abs() < 1e-6);
    assert!((fragment["ptPerUnit"].as_f64().unwrap() * 10. * 25.4 / 72. - 2.).abs() < 1e-6);
}

#[test]
fn grouped_staves_and_right_aligned_credits_fit_the_same_column() {
    for group in ["brace", "bracket"] {
        let source = format!(
            r#"[nota width=120mm,time=4/4,title="春日小调",composer="小舟"] !group({group}){{!staff(高,treble){{C4 D4 E4 G4 | A4 G4 C4/2 |]}} !staff(低,bass){{G3/1 | G3/1 |]}}}}"#
        );
        for view in ["mixed", "staff"] {
            let fragment = exam(&source, view);
            let mm = fragment["requiredWidthPt"].as_f64().unwrap() * 25.4 / 72.;
            assert!(mm <= 120., "{group} {view}: {mm} mm");
        }
    }
}

#[test]
fn a_bar_too_wide_to_print_reports_the_full_ink_instead_of_clipping_it() {
    let source = "[nota width=38mm,time=4/4,lineGap=2mm] C4/16 D4/16 E4/16 F4/16 G4/16 A4/16 B4/16 C5/16 D5/16 E5/16 F5/16 G5/16 A5/16 B5/16 C6/16 D6/16";
    for view in ["staff", "mixed"] {
        let fragment = exam(source, view);
        let required = fragment["requiredWidthPt"].as_f64().unwrap();
        assert!(required * 25.4 / 72. > 38.);
        let svg = fragment["svg"].as_str().unwrap();
        let actual: f64 = svg
            .split_once("width=\"")
            .unwrap()
            .1
            .split_once("pt")
            .unwrap()
            .0
            .parse()
            .unwrap();
        assert!((actual - required).abs() < 1e-6);
        let scale = fragment["ptPerUnit"].as_f64().unwrap();
        assert!((scale * 10. * 25.4 / 72. - 2.).abs() < 1e-6);
    }
}

#[test]
fn courtesy_meter_fits_the_printed_column_before_a_break() {
    for meter in ["3/4", "12/8"] {
        let source = format!(
            "[nota time=2/4,width=180mm,lineGap=1.6mm] C5 D5 | E5 F5 :|: !lineBreak !toTime({meter}) G5"
        );
        let fragment = exam(&source, "staff");
        let hits = fragment["hits"].as_array().unwrap();
        let first = hits.iter().position(|h| h["id"]["kind"] == "system").unwrap();
        let right = hits[first]["ink"][2].as_f64().unwrap();
        let next = hits.iter().any(|hit| {
            hit["up"] == first && hit["hdr"] == "signature" &&
                hit["ink"][2].as_f64().is_some_and(|x| (right - x).abs() < 3.)
        });
        assert!(next, "缺少行尾预告拍号 {meter}");
        let mm = fragment["requiredWidthPt"].as_f64().unwrap() * 25.4 / 72.;
        assert!(mm <= 180., "{meter}: {mm} mm");
    }
}
