mod support;
use nota_projection::base::geom::Rect;
use nota_scene::scene::{
    index::{page_hits_geom, Hit},
    IdentityKind,
};
use nota_score::{timing, MarkKind, NotaScore};

fn hits(score: &NotaScore, view: &str) -> Vec<Hit> {
    support::with_env(|env| {
        let (pages, _) = nota_layout::layout(score, &timing(score).unwrap(), view, 320., env).unwrap();
        page_hits_geom(&pages[0], env).0
    })
}

fn marked(h: &Hit, mark: u32) -> bool {
    h.data.as_ref().and_then(|d| d.get("markId")?.as_u64()) == Some(mark as u64)
}
fn kind(h: &Hit, k: IdentityKind) -> bool {
    h.id.as_ref().is_some_and(|id| id.kind == k)
}
fn ordered(ink: &[Rect], view: &str) {
    assert!(ink.windows(2).all(|r| r[0].bottom < r[1].top), "{view} {ink:?}");
}

#[test]
fn each_finger_tracks_the_original_note_and_stacks_in_pitch_order() {
    let score =
        nota_script::parse("!finger(5,note=1) !finger(1,note=2) !finger(3,note=3) <G4 C4 E4>").unwrap();
    let music = score.music().unwrap();
    let index = music.index().unwrap();
    let chord = index.events[&index.sequence[0]].event;
    for view in ["staff", "mixed", "single"] {
        let items = hits(&score, view);
        let mut boxes = vec![];
        for n in nota_notation::stacked(chord).iter().rev() {
            let mark = music
                .marks
                .iter()
                .find(|m| matches!(m.kind,MarkKind::Finger{note,..} if note==n.id))
                .unwrap();
            let rows = items.iter().filter(|h| marked(h, mark.id.0)).collect::<Vec<_>>();
            assert_eq!(rows.len(), 1);
            let h = rows[0];
            assert!(kind(h, IdentityKind::Annotation));
            assert_eq!(h.data.as_ref().unwrap()["noteId"], n.id.0);
            assert_eq!(h.data.as_ref().unwrap()["eventId"], chord.id.0);
            boxes.push(h.ink.unwrap());
        }
        ordered(&boxes, view);
        let x = |b: &Rect| (b.left + b.right) / 2.;
        assert!(boxes.iter().all(|b| (x(b) - x(&boxes[0])).abs() < 0.01));
        let top = items
            .iter()
            .filter(|h| kind(h, IdentityKind::Note))
            .map(|h| h.ink.unwrap().top)
            .fold(f64::INFINITY, f64::min);
        assert!(boxes.last().unwrap().bottom < top, "{view} {boxes:?} {top}");
    }
}

#[test]
fn tempo_dynamics_and_words_clear_arcs_and_lyrics() {
    let score = nota_script::parse(
        r#"!tempo(96) !text("轻快") !mf !text("下方",below) !lyric("花") !slur{C4 D4 E4}"#,
    )
    .unwrap();
    for view in ["staff", "mixed"] {
        let items = hits(&score, view);
        let mark = |name: &str| {
            let id = score
                .music()
                .unwrap()
                .marks
                .iter()
                .find(|m| match &m.kind {
                    MarkKind::Point { name: key, args, .. } => {
                        if key == "text" {
                            args[0] == name
                        } else {
                            key == name
                        }
                    }
                    _ => false,
                })
                .unwrap()
                .id;
            items.iter().find(|h| marked(h, id.0)).unwrap().ink.unwrap()
        };
        let ink = |k| {
            items
                .iter()
                .filter(|h| kind(h, k))
                .map(|h| h.ink.unwrap())
                .reduce(|a, b| a.union(&b))
                .unwrap()
        };
        let music = ink(IdentityKind::Note).union(&ink(IdentityKind::Slur));
        ordered(
            &[
                mark("tempo"),
                mark("轻快"),
                music,
                mark("mf"),
                mark("下方"),
                ink(IdentityKind::Syllable),
            ],
            view,
        );
    }
}

#[test]
fn unison_ties_preserve_both_note_ids_in_each_layer() {
    let score = nota_script::parse("<C4~(2) C4~(1)> <C4 C4>").unwrap();
    for view in ["staff", "mixed"] {
        let items = hits(&score, view);
        let mut boxes = vec![];
        for mark in &score.music().unwrap().marks {
            let MarkKind::Tie { from, to } = mark.kind else {
                continue;
            };
            let mut ys = vec![];
            for h in items.iter().filter(|h| marked(h, mark.id.0)) {
                let d = h.data.as_ref().unwrap();
                assert_eq!(d["noteId"], from.0);
                assert_eq!(d["endNoteId"], to.0);
                ys.push(h.ink.unwrap().top);
            }
            assert_eq!(ys.len(), if view == "mixed" { 2 } else { 1 });
            ys.sort_by(f64::total_cmp);
            boxes.push(ys);
        }
        assert_eq!(boxes.len(), 2);
        assert!(
            boxes[0].iter().zip(&boxes[1]).all(|(a, b)| (b - a).abs() > 1.),
            "{view} {boxes:?}"
        );
    }
}

#[test]
fn a_dense_stack_of_ornaments_and_arcs_does_not_cover_the_tempo() {
    let score = nota_script::parse("!tempo(112) !finger(3) !trill !fermata !upBow !slur{G5~ G5 A5}").unwrap();
    for view in ["staff", "mixed"] {
        let items = hits(&score, view);
        let ink = |name: &str| {
            let mark = score
                .music()
                .unwrap()
                .marks
                .iter()
                .find(|m| match &m.kind {
                    MarkKind::Point { name: key, .. } => key == name,
                    MarkKind::Finger { .. } => name == "finger",
                    _ => false,
                })
                .unwrap();
            items.iter().find(|h| marked(h, mark.id.0)).unwrap().ink.unwrap()
        };
        let mut arcs = items
            .iter()
            .filter(|h| kind(h, IdentityKind::Slur))
            .map(|h| h.ink.unwrap())
            .collect::<Vec<_>>();
        arcs.sort_by(|a, b| a.top.total_cmp(&b.top));
        assert_eq!(arcs.len(), if view == "mixed" { 4 } else { 2 });
        let staff = &arcs[arcs.len() - 2..];
        ordered(
            &[
                ink("tempo"),
                ink("finger"),
                staff[0],
                ink("fermata"),
                ink("upBow"),
                ink("trill"),
                staff[1],
            ],
            view,
        );
        if view == "mixed" {
            assert!(ink("finger").bottom < arcs[0].top && arcs[1].bottom < staff[0].top);
        }
    }
}

#[test]
fn lines_clear_the_local_staff_and_dynamics_after_a_break() {
    let score =
        nota_script::parse("[nota time=2/4] !pedal{!cresc{!8va{C5 D5 | !lineBreak !mf C3 D3}}}").unwrap();
    for view in ["staff", "mixed"] {
        let items = hits(&score, view);
        let ink = |key: &str| {
            let m = score
                .music()
                .unwrap()
                .marks
                .iter()
                .find(|m| match &m.kind {
                    MarkKind::Range { name, .. } | MarkKind::Point { name, .. } => name == key,
                    _ => false,
                })
                .unwrap();
            items
                .iter()
                .filter(|h| marked(h, m.id.0))
                .map(|h| h.ink.unwrap())
                .collect::<Vec<_>>()
        };
        let wedge = ink("cresc");
        let pedal = ink("pedal");
        let octave = ink("8va");
        for line in [&wedge, &pedal, &octave] {
            assert_eq!(line.len(), 2, "{view} {line:?}");
        }
        let low = items
            .iter()
            .filter(|h| kind(h, IdentityKind::Note))
            .map(|h| h.ink.unwrap())
            .max_by(|a, b| a.bottom.total_cmp(&b.bottom))
            .unwrap();
        let mut under = [wedge[1], pedal[1]];
        under.sort_by(|a, b| a.top.total_cmp(&b.top));
        ordered(
            &[
                octave[0],
                wedge[0].union(&pedal[0]),
                octave[1],
                low,
                under[0],
                under[1],
                ink("mf")[0],
            ],
            view,
        );
    }
}

#[test]
fn tempo_and_hairpin_pairs_share_a_row_when_space_permits() {
    let score = nota_script::parse("!allegro !tempo(120) !f !cresc{!slur{C5 D5 E5 F5}}").unwrap();
    for view in ["staff", "mixed"] {
        let items = hits(&score, view);
        let ink = |key: &str| {
            let m = score
                .music()
                .unwrap()
                .marks
                .iter()
                .find(|m| match &m.kind {
                    MarkKind::Range { name, .. } | MarkKind::Point { name, .. } => name == key,
                    _ => false,
                })
                .unwrap();
            items.iter().find(|h| marked(h, m.id.0)).unwrap().ink.unwrap()
        };
        let (tempo, words, dynamic, line) = (ink("tempo"), ink("allegro"), ink("f"), ink("cresc"));
        assert!(
            words.right < tempo.left && (tempo.bottom - words.bottom).abs() < 1.,
            "{view} {tempo:?} {words:?}"
        );
        assert!(
            dynamic.right < line.left && (dynamic.top + dynamic.bottom - line.top - line.bottom).abs() < 2.,
            "{view} {dynamic:?} {line:?}"
        );
    }
}

#[test]
fn ending_brackets_clear_lyrics_on_the_preceding_system() {
    let score = nota_script::parse(
        r#"|: !lyric("春") C4 | !lineBreak [1 !lyric("风") D4 | !lineBreak E4] :| [2 F4] |]"#,
    ).unwrap();
    // 逐个检查下一行落在歌词下方的图元。左端的小节号可以和右侧歌词等高。
    fn mark_shapes(n: &mut nota_scene::scene::Node) {
        if !n.is_group() && n.id.is_none() {
            n.id = Some(nota_jianpu::compose::ctx::ident(IdentityKind::Symbol));
        }
        for child in &mut n.k {
            mark_shapes(child);
        }
    }
    for view in ["staff", "mixed", "single", "original"] {
        let hits = support::with_env(|env| {
            let (mut pages, _) = nota_layout::layout(&score, &timing(&score).unwrap(), view, 320., env).unwrap();
            mark_shapes(pages[0].root.as_mut().unwrap());
            page_hits_geom(&pages[0], env).0
        });
        let rows: Vec<_> = hits.split(|h| kind(h, IdentityKind::System)).skip(1).collect();
        assert_eq!(rows.len(), 3);
        for pair in rows.windows(2) {
            let lyric = pair[0].iter().find(|h| kind(h, IdentityKind::Syllable)).unwrap().ink.unwrap();
            let below: Vec<_> = pair[1].iter().filter_map(|h| h.ink)
                .filter(|r| r.left < lyric.right && r.right > lyric.left).collect();
            assert!(!below.is_empty());
            assert!(below.iter().all(|r| r.top > lyric.bottom), "{view} {lyric:?} {below:?}");
        }
    }
}
