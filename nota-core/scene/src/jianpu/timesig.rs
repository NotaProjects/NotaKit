//! 分数式简谱拍号。一切长度都是小节线高 H 的比例；两个数字各离分数线一格（墨迹到墨迹）。

use nota_projection::base::geom::{Point, Rect};
use crate::scene::Node;
use crate::text::Font;

use crate::Env;

#[derive(Clone, Debug, PartialEq)]
pub struct TimeSigStyle {
    /// 小节线高 H
    pub height: f64,
    /// 分数线的 y（相对基线）
    pub center_y: f64,
    pub rule_width: f64,
    pub color: f64,
    /// 数字字体（字号由 `digit_ratio × H` 定）
    pub font: Font,
    pub text_digits: bool,
    pub digit_ratio: Option<f64>,
    /// 分数线长度 ÷ H，按每一位数字算
    pub rule_length_ratio: Option<f64>,
}

/// 数字墨迹与分数线墨迹之间的净距 ÷ 拍值字号。竖向只认拍值字号、上下对称：按某一档数字大小反算的「基线 ÷ H」比例常量，
/// 换到混排的 0.75 H 数字就散架（两个数字挤到一处、分数线压在下数字上）。分数线长度同理要按数字另给（`rule_length_ratio`）。
pub const TIME_SIG_GAP_EM: f64 = 1.0 / 9.0;
pub const TIME_SIG_DIGIT_RATIO: f64 = 0.65;

pub fn time_digits(label: &str) -> String {
    label.chars().filter_map(|c| match c {
        '+' => Some('\u{e08c}'),
        _ => char::from_u32(0xe080 + c.to_digit(10)?),
    }).collect()
}

// 散拍沿用谱面中的拍号锚点。只补这个 Bravura 没有的符号。
pub fn free_meter(height: f64, center: f64) -> Node {
    let mut n = Node::path();
    let p = n.path_mut();
    p.fill = true;
    p.fill_color = nota_projection::base::geom::colors::BLACK;
    p.move_to(2., 14.); p.line_to(21., 14.); p.line_to(21., 16.); p.line_to(2., 16.); p.close();
    p.move_to(5., 8.); p.line_to(9., 7.); p.line_to(9., 23.); p.line_to(5., 24.); p.close();
    p.move_to(13.1, 6.8); p.line_to(17.6, 5.8); p.line_to(17.6, 16.);
    p.cubic_to(17.6, 24.6, 15.5, 30., 8., 34.1);
    p.line_to(7.2, 33.); p.cubic_to(12.4, 28.6, 13.1, 23., 13.1, 16.); p.close();
    let k = height / 40.;
    for pt in p.segs.iter_mut().flat_map(|segment| segment.pts.chunks_exact_mut(2)) {
        pt[0] *= k;
        pt[1] = (pt[1] - 20.) * k + center;
    }
    n
}
pub const TIME_SIG_RULE_LENGTH_RATIO: f64 = 0.28125;

fn digits(n: f64) -> usize {
    nota_projection::base::js::num_to_string(n).encode_utf16().count()
}

/// 拍号占的宽（即分数线长）：只由 H 与位数定。
pub fn time_sig_width(beats: f64, beat_type: f64, h: f64, digit_ratio: Option<f64>, rule_length_ratio: Option<f64>) -> f64 {
    let d = digits(beats).max(digits(beat_type)) as f64;
    d * match rule_length_ratio {
        Some(r) => h * r,
        None => h * digit_ratio.unwrap_or(TIME_SIG_DIGIT_RATIO) * 0.5,
    }
}

/// 分数式拍号：图元相对自身原点，x 从 0 起，宽度即分数线长度。`items` = [分子, 分母, 分数线]。
#[derive(Clone, Debug, PartialEq)]
pub struct TimeSigGlyph {
    pub items: Vec<Node>,
    pub width: f64,
    ink: Rect,
}

/// 简谱与简五对照的谱头，调号末笔到拍号的间隙按调号字号计算。
pub const KEY_METER_GAP_EM: f64 = 2.0 / 3.0;

impl TimeSigGlyph {
    /// 谱头拍号以等号中心为原点，曲中变拍仍按小节线高度排。
    pub fn header(beats: f64, unit: f64, label: Option<&str>, font: &Font, text_digits: bool, color: f64, env: &Env) -> Self {
        let free = label == Some("free");
        let rule = font.size * 0.05;
        let style = TimeSigStyle {
            height: if free { font.size * 4.0 / 3.0 } else { font.size },
            center_y: if free { 0.0 } else { rule / 2.0 },
            rule_width: rule,
            color,
            font: font.clone(),
            text_digits,
            digit_ratio: None,
            rule_length_ratio: None,
        };
        Self::labeled(beats, unit, &style, env, label)
    }

    pub fn new(beats: f64, beat_type: f64, style: &TimeSigStyle, env: &Env) -> TimeSigGlyph {
        Self::labeled(beats, beat_type, style, env, None)
    }

    pub fn labeled(beats: f64, beat_type: f64, style: &TimeSigStyle, env: &Env, label: Option<&str>) -> TimeSigGlyph {
        let h = style.height;
        if label == Some("free") {
            let center = style.center_y;
            return TimeSigGlyph {
                items: vec![free_meter(h, center)], width: h * 0.56,
                ink: Rect::new(0., center - h * 0.36, h * 0.56, center + h * 0.36),
            };
        }
        let size = h * style.digit_ratio.unwrap_or(TIME_SIG_DIGIT_RATIO);
        let font = if style.text_digits {
            style.font.with_size(size)
        } else {
            Font { family: "Bravura".into(), size: size * 1.4, bold: false, italic: false }
        };
        let y = style.center_y - style.rule_width / 2.0;
        let mk = |s: String| -> (Node, f64, Rect) {
            let s = if style.text_digits { s } else { time_digits(&s) };
            let mut tf = Node::text(s.clone(), font.clone());
            tf.text_mut().color = style.color;
            let w = tf.text_ref().unwrap().measure(env.mc);
            (tf, w, font.char_bound(env.mc, &s))
        };
        let (mut up, up_w, up_ink) = mk(label.map(str::to_owned).unwrap_or_else(|| nota_projection::base::js::num_to_string(beats)));
        let (mut lo, lo_w, lo_ink) = mk(nota_projection::base::js::num_to_string(beat_type));
        let width = time_sig_width(beats, beat_type, h, style.digit_ratio, style.rule_length_ratio).max(up_w).max(lo_w);
        let gap = size * TIME_SIG_GAP_EM;
        up.set_y(y - style.rule_width / 2.0 - gap - up_ink.bottom);
        up.set_x((width - up_w) / 2.0);
        lo.set_y(y + style.rule_width / 2.0 + gap - lo_ink.top);
        lo.set_x((width - lo_w) / 2.0);
        let mut rule = Node::line();
        let l = rule.line_mut();
        l.stroke_width = style.rule_width;
        l.stroke_color = style.color;
        l.p0 = Point::new(0.0, y);
        l.p1 = Point::new(width, y);
        let ink = up_ink
            .offset(up.x(), up.y())
            .union(&lo_ink.offset(lo.x(), lo.y()))
            .union(&Rect::new(0.0, y - style.rule_width / 2.0, width, y + style.rule_width / 2.0));
        TimeSigGlyph { items: vec![up, lo, rule], width, ink }
    }

    /// 分数线（`items[2]`）
    pub fn rule(&self) -> &Node {
        &self.items[2]
    }

    /// 墨迹盒（本地坐标）
    pub fn box_(&self) -> Rect {
        self.ink
    }
}
