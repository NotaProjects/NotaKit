//! 跨系统的渐变线、踏板线和八度线逐段让开本行的音符、奏法与连线。
use super::*;
use nota_projection::base::geom::Rect;

pub(super) fn place_lines(score: &mut StaffLayout) {
    for i in 0..score.systems.len() {
        let sys = SysId(i);
        for k in 0..score[sys].staves.len() {
            score.systems[i].staves[k].lines.clear();
            let st = &score[sys].staves[k];
            let part = &score[st.part()];
            if part.lines.is_empty() {
                continue;
            }
            let sky = score.sys_staff_skyline(sys, k, true);
            let mut above = MarkLane::new(sky.above, 0.);
            let mut below = MarkLane::new(sky.below, st.height());
            let mut lines = vec![];
            for &line in &part.lines {
                if let Some(seg) = segment(score, sys, line, &mut above, &mut below) {
                    lines.push(seg);
                }
            }
            score.systems[i].staves[k].lines = lines;
        }
    }
}

fn segment(
    score: &StaffLayout,
    sys: SysId,
    line: SpanLine,
    upper: &mut MarkLane,
    lower: &mut MarkLane,
) -> Option<LineSegment> {
    let first = score[score[line.start].measure].measure_info;
    let last = score[score[line.end].measure].measure_info;
    let ms = &score[sys].measures;
    if last < ms[0] || first > *ms.last()? {
        return None;
    }
    let starts = score[first].system == Some(sys);
    let ends = score[last].system == Some(sys);
    let mut left = if starts {
        score.measure_xpos(first) + score.measure_get_ent_pos(first, &score[line.start].offset)
    } else {
        score.measure_get_ent_pos(ms[0], &Fraction::default())
    };
    let mut right = if ends {
        let ch = &score[line.end];
        let mut offset = ch.offset;
        if line.start == line.end && !matches!(line.kind, LineKind::Octave { .. }) {
            offset = ch.end_offset;
        }
        let x = score.measure_xpos(last) + score.measure_get_ent_pos(last, &offset);
        if matches!(line.kind, LineKind::Octave { .. }) {
            x + ch.notehead_width(score.meta)
        } else {
            x
        }
    } else {
        score.sys_width(sys)
    };
    // 最后一音正好落在下一行开头，续段仍需画出末端的钩或开口。
    if !starts && ends && right <= left {
        right = left + score[line.end].notehead_width(score.meta);
    }
    let mut dynamics = [None, None];
    let mut reserve_left = left;
    let mut reserve_right = right;
    let mut half = 7.5_f64;
    if matches!(line.kind, LineKind::Wedge { .. }) {
        for (i, (active, c)) in [(starts, line.start), (ends && line.end != line.start, line.end)]
            .into_iter()
            .enumerate()
        {
            if !active {
                continue;
            }
            let md = score[c].measure;
            let Some(&t) = score[md]
                .text_blocks
                .iter()
                .find(|&&t| score[t].kind == "dynamics" && score[t].offset == score[c].offset)
            else {
                continue;
            };
            let b = score[t].ink.bounds.offset(score.pm_xpos(md) + score[t].x, 0.);
            let (a, z) = if i == 0 {
                (b.right + 4., right)
            } else {
                (left, b.left - 4.)
            };
            if z - a < 16. {
                continue;
            }
            left = a;
            right = z;
            half = half.max(b.height() / 2.);
            reserve_left = reserve_left.min(b.left);
            reserve_right = reserve_right.max(b.right);
            dynamics[i] = Some(t);
        }
    }
    let mut glyph = String::new();
    let (top, bottom, above) = match line.kind {
        LineKind::Wedge { .. } => (-half, half, false),
        LineKind::Pedal => (-10., 0., false),
        LineKind::Octave { above, double } => {
            glyph = gs(match (starts, double, above) {
                (false, true, _) => "quindicesima",
                (false, false, _) => "ottava",
                (true, true, true) => "quindicesimaAlta",
                (true, false, true) => "ottavaAlta",
                (true, true, false) => "quindicesimaBassaMb",
                (true, false, false) => "ottavaBassaVb",
            });
            let scale = score.options.music_font.size / 40.;
            right = right.max(left + smufl_width(score.meta, &glyph) * scale);
            let top = (-smufl_top(score.meta, &glyph) * scale).min(if above { -9. } else { -17. });
            let bottom = (-smufl_bottom(score.meta, &glyph) * scale).max(0.);
            (top, bottom, above)
        }
    };
    if right <= left {
        return None;
    }
    let lane = if above { upper } else { lower };
    reserve_right = reserve_right.max(right);
    let distance = lane.edge(reserve_left, reserve_right) + AUTO_LINE_GAP;
    let y = if above { -distance - bottom } else { distance - top };
    lane.reserve(reserve_left, reserve_right, distance + bottom - top);
    let ink = Rect::new(left, y + top, right, y + bottom);
    Some(LineSegment {
        mark_id: line.mark_id,
        kind: line.kind,
        starts,
        ends,
        glyph,
        dynamics,
        ink,
        y,
    })
}
