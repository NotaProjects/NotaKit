//! 一条跨行记号的各段共享原始 MarkId，续段只保留实际起止点上的竖钩。
use super::*;
use crate::model::{LineKind, LineSegment};

pub(super) fn draw_segment(score: &StaffLayout, container: &mut Node, seg: &LineSegment, env: &Env) {
    let mut n = match seg.kind {
        LineKind::Wedge { crescendo } => {
            let half = 7.5;
            let half0 = if !seg.starts {
                half * 0.6
            } else if crescendo {
                0.
            } else {
                half
            };
            let half1 = if !seg.ends {
                half * 0.6
            } else if crescendo {
                half
            } else {
                0.
            };
            hairpin_path(&HairpinSpec {
                x0: seg.ink.left,
                x1: seg.ink.right,
                y: seg.y,
                half0,
                half1,
                line_width: 1.,
                color: BLACK,
            })
        }
        LineKind::Pedal => {
            let b = seg.ink;
            let mut path = Node::path();
            let p = path.path_mut();
            p.fill = false;
            p.stroke = true;
            p.stroke_color = BLACK;
            p.stroke_width = 1.;
            p.move_to(b.left, if seg.starts { b.top } else { b.bottom });
            if seg.starts {
                p.line_to(b.left, b.bottom);
            }
            p.line_to(b.right, b.bottom);
            if seg.ends {
                p.line_to(b.right, b.top);
            }
            path
        }
        LineKind::Octave { above, .. } => octave(score, seg, above, env),
    };
    n.id = Some(Identity {
        id: Some(seg.mark_id.0),
        ..ident(IdentityKind::Annotation)
    });
    n.data
        .get_or_insert_with(Default::default)
        .insert("markId".into(), seg.mark_id.0.into());
    container.push(n);
}

fn octave(score: &StaffLayout, seg: &LineSegment, above: bool, env: &Env) -> Node {
    let mut g = Node::group();
    let fs = score.options.music_font.size;
    add_smufl(&mut g, &seg.glyph, seg.ink.left, seg.y, fs, env);
    let start = seg.ink.left + smufl_width(score.meta, &seg.glyph) * fs / 40. + 3.;
    let end = seg.ink.right;
    if start >= end {
        return g;
    }
    let y = seg.y - 9.;
    let mut n = Node::path();
    let p = n.path_mut();
    p.fill = false;
    p.stroke = true;
    p.stroke_color = BLACK;
    p.stroke_width = 1.;
    let mut x = start;
    while x < end {
        p.move_to(x, y);
        p.line_to((x + 4.).min(end), y);
        x += 8.;
    }
    if seg.ends {
        p.move_to(end, y);
        p.line_to(end, y + if above { 8. } else { -8. });
    }
    g.push(n);
    g
}
