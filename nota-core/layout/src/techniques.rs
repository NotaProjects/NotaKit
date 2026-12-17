//! 扩展 Dolce 的八度线、踏板线与简谱震音。五线谱已有的记号沿用原排版。
use super::annotations::Annotation;
use nota_scene::{
    jptremolo::jp_tremolo_strokes,
    prims::{line_item, music_ink, music_text, stroke_path},
    scene::Node,
    text::Font,
    Env,
};
use nota_projection::base::geom::{colors::BLACK, Rect};

impl Annotation {
    /// 只移动谱行上、下方的独立记号。括号、圈选和震音始终贴着原音。
    pub(super) fn clearance(&self, area: Rect, extent: Rect, ink: &[Rect], u: f64) -> f64 {
        let below = match self.kind.as_str() {
            "figures" | "pedal" | "pedalUp" | "pedalLine" | "8vb" | "15mb" => true,
            "turn" | "invertedTurn" | "8va" | "15ma" | "tuplet" => false,
            _ => return 0.,
        };
        // 两侧都按向外为正计算。只越过相交的墨迹，保留与远处文字之间的空隙。
        let sign = if below { 1. } else { -1. };
        let start = if below { area.bottom } else { -area.top };
        let end = if below { extent.bottom } else { -extent.top };
        let mut intervals = ink
            .iter()
            .filter(|r| r.right >= extent.left && r.left <= extent.right)
            .map(|r| if below { (r.top, r.bottom) } else { (-r.bottom, -r.top) })
            .filter(|&(_, b)| b > start)
            .collect::<Vec<_>>();
        intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut shift = 0_f64;
        for (a, b) in intervals {
            if a > end + shift + 2. * u {
                break;
            }
            shift = shift.max(b - start);
        }
        sign * shift
    }

    pub(super) fn visible(&self, view: &str, numeric: bool) -> bool {
        match self.kind.as_str() {
            "tuplet" => view == "mixed" && numeric,
            "tremolo" => numeric,
            "turn" | "8va" | "8vb" | "15ma" | "15mb" | "pedalLine" => view == "original",
            "figures" | "pedal" | "pedalUp" | "caesura" | "invertedTurn" => view != "mixed" || !numeric,
            _ => true,
        }
    }

    pub(super) fn technique(&self, area: Rect, numeric: bool, env: &Env) -> (Node, Rect) {
        let mut g = Node::group();
        let mut bounds = area;
        let mid = (area.left + area.right) / 2.;
        let s = if numeric { 0.6 } else { 1. };
        let kind = self.kind.as_str();
        if kind == "pedalLine" {
            let mut path = stroke_path(BLACK, s);
            let p = path.path_mut();
            let y = area.bottom + 12. * s;
            p.move_to(area.left, y - 7. * s);
            p.line_to(area.left, y);
            p.line_to(area.right, y);
            p.line_to(area.right, y - 7. * s);
            g.push(path);
            bounds.bottom = y;
            return (g, bounds);
        }
        if kind == "tremolo" {
            let count = self.args.first().and_then(|v| v.parse().ok()).unwrap_or(3);
            let (strokes, width) = jp_tremolo_strokes(count, 10.);
            let x = mid - (width + strokes[0].x0) / 2.;
            let y = (area.top + area.bottom) / 2.;
            for t in strokes {
                g.push(line_item(x + t.x0, y + t.y0, x + t.x1, y + t.y1, t.thick, BLACK));
            }

            return (g, bounds);
        }
        let glyph = match kind {
            "pedal" => "\u{e650}",
            "pedalUp" => "\u{e655}",
            "caesura" => "\u{e4d1}",
            "turn" => "\u{e567}",
            "invertedTurn" => "\u{e568}",
            "8va" => "\u{e511}",
            "8vb" => "\u{e51c}",
            "15ma" => "\u{e515}",
            "15mb" => "\u{e51d}",
            _ => return (g, bounds),
        };
        let octave = matches!(kind, "8va" | "8vb" | "15ma" | "15mb");
        let below = matches!(kind, "pedal" | "pedalUp" | "8vb" | "15mb");
        let size = if octave {
            14.
        } else if numeric && below {
            15.
        } else {
            32. * s
        };
        let font = Font::new("Bravura", size);
        let b = music_ink(glyph, &font, true, env);
        let x = if octave {
            area.left
        } else if kind == "caesura" {
            area.right + 4. * s
        } else {
            mid - b.width() / 2.
        };
        // 休止间隔写在音符右上，避开正上方的装饰音与行首拍号。
        let gap = if numeric && (below || octave) { 5.5 } else { 5. * s };
        let y = if kind == "caesura" {
            area.top - b.height() * 0.8
        } else if below {
            area.bottom + gap
        } else {
            area.top - b.height() - gap
        };
        let mut node = music_text(glyph, font, BLACK);
        node.shift(x - b.left, y - b.top);
        g.push(node);
        bounds = bounds.union(&Rect::new(x, y, x + b.width(), y + b.height()));
        if octave {
            let mut left = x + b.width() + 1.5;
            let line_y = y + b.height() / 2.;
            let mut path = stroke_path(BLACK, s);
            let p = path.path_mut();
            if left < area.right {
                while left < area.right {
                    p.move_to(left, line_y);
                    p.line_to((left + 2.5).min(area.right), line_y);
                    left += 5.;
                }
                p.move_to(area.right, line_y);
                p.line_to(area.right, line_y + if below { -4. } else { 4. });
                g.push(path);
            }
        }
        (g, bounds)
    }
}
