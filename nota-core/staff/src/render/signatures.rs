use super::*;

// -----------------------------------------------------------------------
// drawStaff

pub(super) fn draw_staff(
    score: &StaffLayout,
    container: &mut Node,
    ps: PsRef,
    staff_lines: f64,
    gap: f64,
    ypos: f64,
    w: f64,
) {
    let nota = score.part_staff(ps).get_notation(&Fraction::int(0.0));
    if nota == Notation::JianPu {
        return;
    }
    let mut grp = translated(0.0, ypos);
    // 单线谱沿用五线谱的中线坐标，拍号、符干和反复点共用同一套定位。
    if score.options.single_line {
        add_line(&mut grp, 0., 2. * gap, w, 2. * gap, score.options.line_widths.staff);
        container.push(grp);
        return;
    }
    let mut l = 0.0;
    while l < staff_lines {
        add_line(&mut grp, 0.0, l * gap, w, l * gap, score.options.line_widths.staff);
        l += 1.0;
    }
    container.push(grp);
}

// -----------------------------------------------------------------------
// drawClef

/// 打击乐谱号照原谱画两道细竖线（不用 Bravura 字形）：各粗 0.2 格、相隔 0.3 格，从第二线到第四线。占位仍按字形宽，竖线画在它中间
fn draw_percussion_clef(container: &mut Node, xpos: f64, sc: f64) {
    let (w, gap, glyph_w) = (2.0 * sc, 3.0 * sc, 15.28 * sc);
    let x0 = xpos + (glyph_w - (2.0 * w + gap)) / 2.0;
    let (y0, h) = (20.0 - 10.0 * sc, 20.0 * sc);
    container.push(fill_rect(BLACK, x0, y0, w, h));
    container.push(fill_rect(BLACK, x0 + w + gap, y0, w, h));
}

pub(super) fn draw_clef(clef: &ClefSig, container: &mut Node, xpos: f64, font_size: f64, sc: f64, env: &Env) {
    if is_glyph(&clef.sign, "unpitchedPercussionClef1") {
        draw_percussion_clef(container, xpos, sc);
        return;
    }
    let y = 50.0 - clef.line * 10.0;
    if sc != 1.0 {
        add_smufl_scaled(container, &clef.sign, xpos, y, font_size, sc, sc, env);
    } else {
        add_smufl(container, &clef.sign, xpos, y, font_size, env);
    }
}

// -----------------------------------------------------------------------
// drawKeyAccid

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_key_accid(
    container: &mut Node,
    clef: &ClefSig,
    num: f64,
    sym: &str,
    skip: f64,
    x_off: f64,
    font_size: f64,
    env: &Env,
) {
    let inc = if num > 0.0 { 4.0 } else { 3.0 }; // 降号步进为 3
    let init_step = if num > 0.0 { 52.0 } else { 48.0 };
    let max_step = if num > 0.0 { 46.0 } else { 44.0 };
    let sk = skip.abs();
    let mut i = sk;
    while i < num.abs() {
        let mut step = init_step + i * inc;
        while step > max_step {
            step -= 7.0;
        }
        let mut base = clef.top_pitch();
        while base < 45.0 {
            base += 7.0;
        }
        let line = step - base;
        let y = -line * 5.0;
        add_smufl(container, sym, 10.0 * (i - sk) + x_off, y, font_size, env);
        i += 1.0;
    }
}

pub(super) fn draw_key(score: &StaffLayout, container: &mut Node, mif: MeasId, ps: PsRef, x: f64, env: &Env) {
    let ps = score.part_staff(ps);
    let off = &score[mif].offset;
    let key = ps.get_key(off);
    let clef = ps.get_clef(off);
    let cancel = key.cancel;
    let cur = key.fifths;
    if cur == 0.0 && cancel == 0.0 {
        return;
    }

    let g = gs(if cur > 0.0 { "accidentalSharp" } else { "accidentalFlat" });
    let nat = gs("accidentalNatural");
    let mut grp = Node::group();
    let fs = score.options.music_font.size;

    grp.add_class(&format!("nk-key-{}", score[mif].source_index()));
    if cancel * cur < 0.0 {
        draw_key_accid(&mut grp, &clef, cancel, &nat, 0.0, 0.0, fs, env);
        draw_key_accid(&mut grp, &clef, cur, &g, 0.0, cancel.abs() * 10.0, fs, env);
    } else if cur.abs() > cancel.abs() {
        draw_key_accid(&mut grp, &clef, cur, &g, 0.0, 0.0, fs, env);
    } else {
        let skip = (cur - cancel).abs();
        draw_key_accid(&mut grp, &clef, cancel, &nat, cur.abs(), 0.0, fs, env);
        draw_key_accid(&mut grp, &clef, cur, &g, 0.0, skip * 10.0, fs, env);
    }
    if !grp.k.is_empty() {
        grp.m = Matrix33::from_affine([1.0, 0.0, 0.0, 1.0, x, 0.0]);
        container.push(grp);
    }
}

// -----------------------------------------------------------------------
// drawTime

pub(super) fn draw_time(score: &StaffLayout, container: &mut Node, mif: MeasId, ps: PsRef, x: f64, env: &Env) {
    let time = score.part_staff(ps).get_time(&score[mif].offset);
    let dy = 0.0;
    let mut grp = Node::group();
    let fs = score.options.music_font.size;

    grp.add_class(&format!("nk-time-{}", score[mif].source_index()));
    if time.label.as_deref() == Some("free") {
        grp.push(nota_scene::timesig::free_meter(40., 20.));
    } else if time.symbol {
        let sym = gs(if time.beats == 2.0 { "timeSigCutCommon" } else { "timeSigCommon" });
        add_smufl(&mut grp, &sym, 0.0, 20.0, fs, env);
    } else {
        let upper = time
            .label
            .as_deref()
            .map(nota_scene::timesig::time_digits)
            .unwrap_or_else(|| TimeSig::make_number(time.beats));
        add_smufl(&mut grp, &upper, 0.0, 10.0, fs, env);
        let dx = time.label.as_ref().map_or(0., |s| (s.len() - 1) as f64 * 8.);
        add_smufl(&mut grp, &TimeSig::make_number(time.beat_type), dx, 30.0, fs, env);
    }

    if !grp.k.is_empty() {
        grp.m = Matrix33::from_affine([1.0, 0.0, 0.0, 1.0, x, dy]);
        container.push(grp);
    }
}
