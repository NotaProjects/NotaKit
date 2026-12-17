use super::*;

// -----------------------------------------------------------------------
/// 多小节休止：谱表中线上一道粗横杠（两头竖线从第二线到第四线，H 形），谱表上方印小节数。
/// 小节数照原谱用正文衬线体（`word_font`），不用 SMuFL 拍号数字。几小节在排版前已并成这一小节
/// 由记谱推导合并，这里只画一个休止。
const MULTIREST_NUM_SIZE: f64 = 27.0;
pub(super) fn draw_multi_rest(g: &mut Node, score: &StaffLayout, mif: MeasId, env: &Env) {
    let eng = &score.options;
    let m = &score[mif];
    let x0 = m.data_pos + 15.0;
    let x1 = score.measure_get_ent_pos(mif, &m.dur) - 15.0;
    if x1 <= x0 {
        return;
    }
    g.push(fill_rect(BLACK, x0, 15.0, x1 - x0, 10.0));
    add_line(g, x0, 10.0, x0, 30.0, eng.line_widths.stem * 1.5);
    add_line(g, x1, 10.0, x1, 30.0, eng.line_widths.stem * 1.5);
    let text = js::num_to_string(m.multi_rest);
    let font = Font::new(eng.word_font.as_str(), MULTIREST_NUM_SIZE);
    let x = (x0 + x1) / 2.0 - font.measure_text(env.mc, &text) / 2.0;
    g.push(text_item(&text, font, BLACK, x, -4.0, false, env));
}

/// 全音符震音一道斜线的横宽（tenths）
const WHOLE_TREMOLO_W: f64 = 12.4;
/// 全音符的单音震音：`n` 道斜线，左缘在 `x0`、斜线组中心纵向在 `cy`。
///
/// 斜线不用 Bravura 的 tremolo 字形（太平），照原谱（Sibelius）自己画陡一些的平行四边形。
/// 摆位（调用处算）照原谱、用户定：画在假想符干那一侧——斜线组中心在符干起端的音头
/// （符干朝下是最高的头）往符干方向 1 格、音头中心右边约 1.7 格，和音落在两头之间。
/// 八段锦九份分谱量下来原谱逐处手调过（竖向 −0.5～2 格），通则取的是多数；原文记了位置的
/// （`<tremolo default-x default-y>` → `Notations.tremolo_pos`，斜线墨迹中心相对符头左缘 / 谱表顶线）照它画，矢量识别照原位写出。
/// 没照 GB/T 46846 7.8.3.3 b)：那里是居中画在假想符干上（音头正上 / 正下方）。
pub(super) fn draw_whole_tremolo(g: &mut Node, n: f64, x0: f64, cy: f64) {
    let (w, r, t, s) = (WHOLE_TREMOLO_W, 5.3, 3.0, 4.5);
    let mut i = 0.0;
    while i < n {
        let y = cy + (i - (n - 1.0) / 2.0) * s;
        add_filled_quad(g, x0, y + r / 2.0 - t / 2.0, x0 + w, y - r / 2.0 - t / 2.0, t);
        i += 1.0;
    }
}

/// 震音字形按墨迹中心摆到 (`cx`, `cy`)
pub(super) fn draw_tremolo(g: &mut Node, score: &StaffLayout, glyph: &str, cx: f64, cy: f64, fs: f64, env: &Env) {
    let bb = get_bbox(score.meta, glyph);
    let ox = bb.map_or(0.0, |b| ((b.sw[0] + b.ne[0]) / 2.0) * 10.0);
    let oy = bb.map_or(0.0, |b| -((b.sw[1] + b.ne[1]) / 2.0) * 10.0);
    add_smufl(g, glyph, cx - ox, cy - oy, fs, env);
}

pub(crate) fn f4() -> Fraction {
    Fraction::int(4.0)
}

/// 双音震音的起头 / 收尾道数
pub(super) fn tremolo_pair_of(ch: &crate::model::ChordLayout, start: bool) -> Option<f64> {
    let nt = ch;
    (if start { nt.tremolo_start } else { nt.tremolo_stop }).filter(|v| *v != 0.0 && !v.is_nan())
}

/// 和弦在这条谱表上的符头范围：左缘、右缘、最高与最低符头中心（y 向下）
fn chord_heads(score: &StaffLayout, c: ChordId, sub_staff: usize) -> Option<(f64, f64, f64, f64)> {
    let ch = &score[c];
    let w = ch.notehead_width(score.meta);
    let mut r: Option<(f64, f64, f64, f64)> = None;
    for &n in &ch.notes {
        if score.note_staff(n) != sub_staff || !score.note_visible(n) || score[n].x < 0.0 {
            continue;
        }
        let (x, y) = (score[n].x, score.note_cy(n));
        r = Some(match r {
            None => (x, x + w, y, y),
            Some((l, rr, t, b)) => (l.min(x), rr.max(x + w), t.min(y), b.max(y)),
        });
    }
    r
}

/// 双音震音：两个和弦之间的几道杠（粗细、层距同符杠）。有符干的（二分及更短）接在两根符干的末端；
/// 全音符没有符干，杠悬在两个和弦之间（两端各离符头 0.3 格），按两个和弦合起来离中线最远的音定上下（同符干朝向的通则），
/// 最里一道离最外的符头中心一格半，斜度跟两个和弦最外的音走、至多半格——照 Sibelius 原谱（I will follow him 钢琴 m77–78）。
/// 起止：`Notations.tremolo_start` 到同声部下一个 `tremolo_stop`（调用处配）。
pub(super) fn draw_tremolo_pair(
    score: &StaffLayout,
    container: &mut Node,
    a: ChordId,
    b: ChordId,
    strokes: f64,
    md: PmId,
    sub_staff: usize,
) {
    let (Some((_, ar, at, ab)), Some((bl, _, bt, bb))) =
        (chord_heads(score, a, sub_staff), chord_heads(score, b, sub_staff))
    else {
        return;
    };
    let thick = 5.0;
    let n = js::min(4.0, js::max(1.0, js::round(strokes))) as usize;
    if score[a].note_type().compare_to(&f4()) < 0 {
        let stf_y = score.pm_staff_y(md, sub_staff);
        let up = score[a].stem_up;
        let (lx, rx) = (score.chord_stem_x(a), score.chord_stem_x(b));
        let (ly, ry) = (score.chord_tail_y(a, true) - stf_y, score.chord_tail_y(b, true) - stf_y);
        for k in 0..n {
            let dy = if up { k as f64 * 8.0 } else { -(k as f64) * 8.0 - thick };
            add_filled_quad(container, lx, ly + dy, rx, ry + dy, thick);
        }
        return;
    }
    let up = 20.0 - at.min(bt) <= ab.max(bb) - 20.0;
    let (lx, rx) = (ar + 3.0, bl - 3.0);
    if rx <= lx {
        return;
    }
    // 杠的斜度跟两个和弦最外的音走，至多半格
    let (ya, yb) = if up { (at, bt) } else { (ab, bb) };
    let tilt = js::min(5.0, js::max(-5.0, yb - ya)) / 2.0;
    let mid = (ya + yb) / 2.0;
    for k in 0..n {
        // 最里一道离最外的符头中心一格半
        let y = if up { mid - 15.0 - thick - k as f64 * 8.0 } else { mid + 15.0 + k as f64 * 8.0 };
        add_filled_quad(container, lx, y - tilt, rx, y + tilt, thick);
    }
}
