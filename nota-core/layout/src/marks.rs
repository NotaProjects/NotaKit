use super::annotations::Annotation;
use nota_projection::base::geom::{colors::BLACK, Point, Rect};
use nota_scene::{
    prims::text_item,
    scene::Node,
    text::Font,
    tuplet::{TupletGlyph, TupletKind, TupletStyle},
    Env,
};

impl Annotation {
    pub(super) fn draw(&self, area: Rect, u: f64, numeric: bool, env: &Env) -> (Node, Rect) {
        let mut g = Node::group();
        let pad = if self.kind == "circle" { 5. } else { 3. } * u;
        let (left, right) = (area.left - pad, area.right + pad);
        let mut y = area.top - 4. * u;
        let mut bottom = area.bottom;
        match self.kind.as_str() {
            "figures" => {
                let font = Font::new(super::SCORE_FONT, 13. * u);
                bottom += 4. * u;
                for line in &self.args {
                    let ink = font.char_bound(env.mc, line);
                    let x = (left + right - ink.left - ink.right) / 2.;
                    g.push(text_item(
                        line,
                        font.clone(),
                        BLACK,
                        x,
                        bottom - ink.top,
                        false,
                        env,
                    ));
                    bottom += ink.height() + 2. * u;
                }
            }
            "tuplet" => {
                y -= 4. * u;
                let style = TupletStyle {
                    kind: if self.args.get(1).is_some_and(|v| v=="false") { TupletKind::Number } else { TupletKind::Bracket },
                    color: BLACK,
                    meta: true,
                    music: Font::new("Bravura", 24. * u),
                    line_width: Some(0.85 * u),
                    foot: Some(4. * u),
                    gap_pad: Some(0.1),
                    arc: None,
                };
                let count = self
                    .args
                    .first()
                    .and_then(|arg| arg.parse().ok())
                    .unwrap_or(3.);
                let tuplet = TupletGlyph::new(
                    Point::new(left, y),
                    Point::new(right, y),
                    count,
                    &style,
                    env,
                );
                g.k.extend(tuplet.items);
                y = tuplet.num_box.top;
            }
            "bracket" => return parentheses(area, u, numeric),
            "circle" => {
                let mut path = Node::path();
                let p = path.path_mut();
                p.fill = false;
                p.stroke = true;
                p.stroke_color = BLACK;
                p.stroke_width = 1.05 * u;
                bottom += 4. * u;
                let r = ((right - left) / 2.).min((bottom - y) / 2.).min(11. * u);
                let t = r * 0.448;
                p.move_to(left + r, y);
                p.line_to(right - r, y);
                p.cubic_to(right - t, y, right, y + t, right, y + r);
                p.line_to(right, bottom - r);
                p.cubic_to(right, bottom - t, right - t, bottom, right - r, bottom);
                p.line_to(left + r, bottom);
                p.cubic_to(left + t, bottom, left, bottom - t, left, bottom - r);
                p.line_to(left, y + r);
                p.cubic_to(left, y + t, left + t, y, left + r, y);
                p.close();
                g.push(path);
            }
            _ => return self.technique(area, numeric, env),
        }
        (g, Rect::new(left, y, right, bottom))
    }
}

// 音组两侧的圆括号随音域变高，弧宽按谱表尺度限制，避免跨大音程时挤到邻音。
fn parentheses(area: Rect, u: f64, numeric: bool) -> (Node, Rect) {
    let (top, bottom) = (area.top - 2. * u, area.bottom + 2. * u);
    let height = bottom - top;
    let width = (0.21 * height).clamp(3. * u, 6. * u);
    let pad = 2. * u;
    let weight = if numeric { 1.6 } else { 1.9 } * u;
    let mut group = Node::group();
    for (x, dir) in [(area.left - pad, -1.), (area.right + pad, 1.)] {
        let mut arc = Node::path();
        let p = arc.path_mut();
        p.fill = true;
        p.fill_color = BLACK;
        p.stroke = false;
        let outside = x + dir * width * 4. / 3.;
        let inside = outside - dir * weight * 4. / 3.;
        p.move_to(x, top);
        p.cubic_to(
            outside,
            top + height * 0.21,
            outside,
            bottom - height * 0.21,
            x,
            bottom,
        );
        p.cubic_to(
            inside,
            bottom - height * 0.27,
            inside,
            top + height * 0.27,
            x,
            top,
        );
        p.close();
        group.push(arc);
    }
    (
        group,
        Rect::new(
            area.left - pad - width,
            top,
            area.right + pad + width,
            bottom,
        ),
    )
}
