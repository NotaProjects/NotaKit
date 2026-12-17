use super::BLACK;
use crate::jprow::{center, grace_row, main_row};
use crate::model::{ChordId, PmId, StaffLayout};
use crate::prims::add_line;
use nota_projection::base::js;
use nota_scene::grace::grace_hook;
use nota_scene::scene::Node;
use nota_scene::stack::{beam_y, stack_bottom};
use nota_scene::Env;

/// 减时线（render.cpp::BeamLevelData::drawJianPu）：跨音的，各柱画完再画。
pub(super) fn draw_jp_beams(
    score: &StaffLayout,
    container: &mut Node,
    md: PmId,
    voice: usize,
    env: &Env,
) {
    let font = score.mix_font();

    for &b in &score[md].jp_beams {
        let chords = &score[b].chords;
        if chords.is_empty() || score[chords[0]].voice_index != voice {
            continue;
        }

        for lev in 0..10usize {
            // 收集本层的连续减时线段——同层可有多段，不能用全局首/尾连成一条。
            let mut runs: Vec<(ChordId, ChordId)> = Vec::new();
            let mut start: Option<ChordId> = None;
            let mut end: Option<ChordId> = None;
            for &c in chords {
                if score[c].jp_beam_count() <= lev as f64 {
                    if let (Some(s), Some(e)) = (start, end) {
                        runs.push((s, e));
                    }
                    start = None;
                    end = None;
                    continue;
                }
                if start.is_none() {
                    start = Some(c);
                }
                end = Some(c);
            }
            if let (Some(s), Some(e)) = (start, end) {
                runs.push((s, e));
            }
            if runs.is_empty() {
                break;
            }

            for &(first, last) in &runs {
                let row = if score[first].grace() {
                    grace_row(score, md, first)
                } else {
                    main_row(score)
                };
                let half = |c: ChordId| {
                    font.measure_text(env.mc, &score.note_number(score[c].notes[0])) * row.scale
                        / 2.
                };
                let lx = center(score, first) - half(first);
                let rx = center(score, last) + half(last);
                let y = beam_y(row.ink_bottom, lev as f64 + 1.0, &row.st);

                add_line(container, lx, y, rx, y, row.st.beam_width);
            }
        }
        if score[chords[0]].grace() {
            draw_grace_hook(score, container, md, chords);
        }
    }
}

/// 倚音的尾钩：一串只画一个，挂在离主音最近的那个倚音下面，弯向主音。
fn draw_grace_hook(score: &StaffLayout, container: &mut Node, md: PmId, chords: &[ChordId]) {
    let after = score[chords[0]].after;
    let c = if after {
        chords[0]
    } else {
        chords[chords.len() - 1]
    };
    let ch = &score[c];
    let nt = ch.notes[0];
    let mid = center(score, c);
    let row = grace_row(score, md, c);
    let beams = ch.jp_beam_count();
    let low = js::max(0.0, -score.note_octave_jp(nt));
    let from = if low > 0.0 {
        stack_bottom(row.ink_bottom, beams, low, &row.st) + row.st.gap
    } else {
        beam_y(row.ink_bottom, beams, &row.st)
    };
    let (m, cc) = grace_hook(
        mid,
        from,
        row.ink_bottom - row.ink_top,
        if after { -1.0 } else { 1.0 },
    );
    let mut hook = Node::path();
    let p = hook.path_mut();
    p.fill = false;
    p.stroke = true;
    p.stroke_color = BLACK;
    p.stroke_width = row.st.beam_width;
    p.move_to(m[0], m[1]);
    p.cubic_to(cc[0], cc[1], cc[2], cc[3], cc[4], cc[5]);
    container.push(hook);
}
