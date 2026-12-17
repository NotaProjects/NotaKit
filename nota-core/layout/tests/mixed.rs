mod support;

use nota_projection::base::geom::Rect;
use nota_scene::scene::{index::page_hits_geom, IdentityKind};
use nota_script::parse;
use std::collections::BTreeMap;

/// 数字层按源单音 ID 索引。和弦内的符头命中不能代替简谱单音的命中。
fn draw(source: &str) -> (Vec<Vec<Rect>>, Vec<Rect>) {
    support::with_env(|env| {
        let score = parse(source).unwrap();
        let timing = nota_score::timing(&score).unwrap();
        let (pages, _) = nota_layout::layout(&score, &timing, "mixed", 480., env).unwrap();
        let mut digits = BTreeMap::new();
        let mut bars = vec![];
        for page in &pages {
            for hit in page_hits_geom(page, env).0 {
                let Some(id) = hit.id else { continue };
                if id.kind == IdentityKind::Note {
                    if let Some(n) = hit
                        .data
                        .filter(|d| !d.contains_key("cx"))
                        .and_then(|d| d.get("noteId")?.as_u64())
                    {
                        assert!(digits.insert(n as u32, hit.ink.unwrap()).is_none());
                    }
                } else if id.kind == IdentityKind::Barline {
                    bars.push(hit.ink.unwrap());
                }
            }
        }
        let index = score.music().unwrap().index().unwrap();
        let rows = index
            .sequence
            .iter()
            .map(|id| {
                index.events[id]
                    .event
                    .notes()
                    .iter()
                    .map(|n| {
                        digits
                            .remove(&n.id.0)
                            .unwrap_or_else(|| panic!("{source} 漏掉 {:?}", n.id))
                    })
                    .collect()
            })
            .collect();
        assert!(digits.is_empty());
        (rows, bars)
    })
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 0.01, "{a} 与 {b} 未对齐");
}

#[test]
fn chord_columns_share_the_lowest_digits_baseline() {
    let (notes, _) = draw("C4 <G4 C4 E4> | <E4 G4 C5> F4");
    let baseline = notes[0][0].bottom;
    close(baseline, notes[1][1].bottom);
    close(baseline, notes[2][0].bottom);
    close(baseline, notes[3][0].bottom);
    let [g, c, e] = notes[1][..] else {
        panic!("三和弦要有三个数字")
    };
    close(g.left, c.left);
    close(e.left, c.left);
    assert!(g.bottom < e.top && e.bottom < c.top);
}

#[test]
fn each_voice_and_staff_gets_its_own_row_on_the_same_beats() {
    let (notes, _) = draw("[nota time=4/4] !staff(up,treble){!voice(a){G4/2 A4/2} !voice(b){E4/1} !voice(c){C4/1}} !staff(down,bass){G3/2 A3/2}");
    let g = notes[0][0];
    let e = notes[2][0];
    let c = notes[3][0];
    let bass = notes[4][0];
    let x = |r: Rect| (r.left + r.right) / 2.;
    for digit in [e, c, bass] {
        close(x(g), x(digit));
    }
    close(x(notes[1][0]), x(notes[5][0]));
    assert!(g.bottom < e.top && e.bottom < c.top && c.bottom < bass.top);
}

#[test]
fn bar_height_is_uniform_per_system_and_ignores_isolated_chords() {
    fn top_bars(source: &str) -> Vec<Rect> {
        let (_, mut bars) = draw(source);
        bars.sort_by(|a, b| a.top.total_cmp(&b.top));
        assert_eq!(bars.len(), 4);
        close(bars[0].top, bars[1].top);
        close(bars[0].bottom, bars[1].bottom);
        bars
    }
    let plain = top_bars("C4 D4 | E4 F4");
    let sparse = top_bars("C4 <C4 E4 G4 C5> | E4 F4");
    let dense = top_bars("<C4 E4 G4> <D4 F4> | <E4 G4> F4");
    close(plain[0].height(), sparse[0].height());
    assert!(dense[0].height() > plain[0].height());
}
