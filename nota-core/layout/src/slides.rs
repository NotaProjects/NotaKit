//! 用 Dolce 的符头中心连滑音，简谱直接使用其上滑、下滑箭头。
use super::annotations::Annotation;
use nota_scene::{
    jpslide::jp_slide_arrow,
    prims::line_item,
    scene::{index::Hit, IdentityKind, Node},
};
use nota_projection::base::geom::colors::BLACK;

pub(super) fn slide(mark: &Annotation, hits: &[Hit], numbers: bool) -> Node {
    let mut group = Node::group();
    group.add_class("glissando");
    let up = mark.args.first().is_some_and(|a| a == "up");
    let find = |id: Option<&u32>| {
        hits.iter().find(|h| {
            h.id.as_ref()
                .is_some_and(|tag| tag.kind == IdentityKind::Note && tag.id.as_ref() == id)
                && h.ink.is_some()
                && (numbers || h.data.as_ref().is_some_and(|d| d.contains_key("cy")))
        })
    };
    let first = find(mark.ids.first());
    if numbers {
        if let Some(ink) = first.and_then(|h| h.ink) {
            let arrow = jp_slide_arrow(up, ink.height().clamp(8., 13.));
            let tip = (ink.right + arrow.x1, ink.bottom + arrow.y1);
            for [x, y] in [[arrow.x0, arrow.y0], arrow.arms[0], arrow.arms[1]] {
                group.push(line_item(
                    ink.right + x,
                    ink.bottom + y,
                    tip.0,
                    tip.1,
                    arrow.line_width,
                    BLACK,
                ));
            }
        }
        return group;
    }
    let head = |h: &Hit| {
        let d = h.data.as_ref()?;
        let m = &h.m.as_ref()?.mat;
        Some((
            h.up,
            m[2] + m[0] * d.get("cx")?.as_f64()?,
            m[5] + m[4] * d.get("cy")?.as_f64()?,
        ))
    };
    let a = first.and_then(head);
    let b = find(mark.ids.last()).and_then(head);
    let dy = if up { -8. } else { 8. };
    match (a, b) {
        (Some((i, x, y)), Some((j, u, v))) if i == j && u > x => {
            let offset = ((v - y) * 10. / (u - x)).clamp(-6., 6.);
            let pad = ((u - x) * 0.32).min(10.);
            group.push(line_item(x + pad, y + offset, u - pad, v - offset, 1.35, BLACK));
        }
        _ => {
            if let Some((_, x, y)) = a {
                group.push(line_item(x + 9., y, x + 21., y + dy, 1.35, BLACK));
            }
            if let Some((_, x, y)) = b {
                group.push(line_item(x - 21., y - dy, x - 9., y, 1.35, BLACK));
            }
        }
    }
    group
}
