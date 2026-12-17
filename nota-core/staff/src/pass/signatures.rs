use super::*;

pub(super) fn layout_attr(score: &mut StaffLayout) {
    let zero = Fraction::int(0.0);
    for mi in 0..score.measures.len() {
        let sys = score.measures[mi].system.expect("小节已分到系统里");
        let nsys = score[sys].first_measure == score.measures[mi].index;
        let off = score.measures[mi].offset;

        let has_clef = !score.options.hides("clef")
            && (nsys || score[sys].staves.iter().any(|s| score.part_staff(s.part_staff).clef_change(&off)));
        let has_key = nsys;
        let mut key_change = false;
        let mut time_change = false;
        let mut key_width = 0.0;
        let mut time_width = 0.0;

        for k in 0..score[sys].staves.len() {
            let st = &score[sys].staves[k];
            if !st.staff_visible {
                continue;
            }
            let ps = st.part_staff;
            if score.part_staff(ps).key_change(&off) {
                if nsys && score.measures[mi].index > 0 {
                    let prev = &score.measures[score.measures[mi].index - 1];
                    let psys = prev.system.expect("小节已分到系统里");
                    let prev_stf = score[psys].staves.iter().find(|s| s.part_staff == ps);
                    if prev_stf.is_some_and(|s| s.staff_visible) {
                        key_change = true;
                    }
                } else {
                    key_change = true;
                }
            }
            if score.part_staff(ps).time_change(&off) {
                time_change = true;
            }

            if has_key || key_change {
                let ks = score.part_staff(ps).get_key(&off);
                let w = key_change_width_calc(ks.cancel, ks.fifths);
                if w > key_width {
                    key_width = w;
                }
                let mut jp = false;
                for part in &score.parts {
                    if let Some(&md) = part.measures.get(mi) {
                        for &h in &score[md].harmonies {
                            if f_eq(&score[h].offset, &zero) {
                                jp = true;
                            }
                        }
                    }
                }
                if jp {
                    score.measures[mi].key_offest_jp = Some(-20.0);
                }
            }
            if time_change {
                let ts = score.part_staff(ps).get_time(&off);
                let w = time_sig_width_calc(&ts, score);
                if w > time_width {
                    time_width = w;
                }
            }
        }

        key_change &= !score.options.hides("key");
        let has_key = has_key && !score.options.hides("key");
        time_change &= !score.options.hides("time");
        // parser.cpp::layoutAttr 里 `auto xpos = 5` 是 int，累加拍号宽（字形 bbox，带小数）时逐次截断
        let mif = &mut score.measures[mi];
        let mut xpos = 5.0;
        if has_clef {
            mif.clef_pos = Some(xpos);
            xpos += 32.0;
        }
        if has_key || key_change {
            mif.key_pos = Some(xpos);
            xpos = (xpos + key_width).trunc();
        }
        if time_change {
            mif.time_pos = Some(xpos);
            xpos = (xpos + time_width).trunc();
        }
        if mif.forward && nsys {
            mif.left_barline_pos = xpos + 20.0;
            xpos += 30.0;
        }
        mif.data_pos = xpos;
        mif.data_end = mif.width;

        // 系统行尾的预告调号/拍号：上一行末小节让出 `key_change_width` / `time_change_width`，绘制时只按各自的宽向左放；
        // 额外的 5 tenths 是小节线与预告属性的间距，已在这里的 dataEnd 与小节线位置中预留，绘制时不再重复扣
        if nsys && mif.index > 0 {
            let pi = mif.index - 1;
            let psys = score.measures[pi].system.expect("小节已分到系统里");
            if key_change {
                score[psys].key_change_width = key_width;
                score.measures[pi].data_end -= key_width + 5.0;
            }
            if time_change {
                let width = courtesy_time_width(score, mi);
                score[psys].time_change_width = width;
                score.measures[pi].data_end -= width + 5.0;
            }
        }

        // 宽右小节线（终止线/双线等）占的横向宽度从 dataEnd 扣除
        if let Some(rb) = score.measures[mi].right_barline {
            let lws = &score.options.line_widths;
            let dist = score.options.barline_dist;
            let blw = match rb {
                BarGlyph::Final => lws.heavy_barline + lws.light_barline + dist,
                BarGlyph::Double => lws.light_barline * 2.0 + dist,
                BarGlyph::HeavyHeavy => lws.heavy_barline * 2.0 + dist,
                _ => 0.0,
            };
            score.measures[mi].data_end -= blw;
        }
    }
}

/// `Math.sign`
fn js_sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

pub(super) fn key_change_width_calc(cancel: f64, key: f64) -> f64 {
    let mut res = 5.0;
    if cancel * key < 0.0 {
        res += (cancel.abs() + key.abs()) * 10.0;
    } else {
        res += js::max(key.abs(), cancel.abs()) * 10.0;
        if cancel.abs() > 0.0 && key.abs() > 0.0 && js_sign(cancel) != js_sign(key) {
            res += js::min(key.abs(), cancel.abs()) * 10.0;
        }
    }
    res
}

/// parser.cpp::timeChangeWidth：分子、分母各自逐位累加 timeSigN 字形 bbox 宽，取大者。
pub(super) fn time_sig_width_calc(ts: &TimeSig, score: &StaffLayout) -> f64 {
    if score.options.hides("time") {
        return 0.;
    }
    if let Some(label) = &ts.label {
        return if label == "free" { 23. } else { label.len() as f64 * 18. };
    }
    if ts.symbol {
        return 30.0;
    }
    let width = |n: f64| {
        let mut w = 0.0;
        for c in js::num_to_string(n).chars() {
            w += match score.meta.bbox_by_name(&format!("timeSig{c}")) {
                Some(b) => (b.ne[0] - b.sw[0]) * 10.0,
                None => 10.0,
            };
        }
        w
    };
    js::max(width(ts.beats), width(ts.beat_type))
}

/// 换行前预告下一行的拍号。按落笔点到墨迹右缘量宽，保留数字左侧的字边距。
fn courtesy_time_width(score: &StaffLayout, next: usize) -> f64 {
    let Some(m) = score.measures.get(next) else { return 0. };
    if score.options.hides("time") {
        return 0.;
    }
    let mut width: f64 = 0.;
    for staff in score.parts.iter().flat_map(|p| &p.staves) {
        if !staff.time_change(&m.offset) {
            continue;
        }
        let ts = staff.get_time(&m.offset);
        if ts.symbol || ts.label.is_some() {
            width = width.max(time_sig_width_calc(&ts, score));
        } else {
            let font = Font::new("Bravura", score.options.music_font.size);
            for n in [ts.beats, ts.beat_type] {
                width = width.max(font.char_bound(score.mc, &TimeSig::make_number(n)).right);
            }
        }
    }
    width
}

pub(super) fn courtesy_space(score: &StaffLayout, next: usize) -> f64 {
    let width = courtesy_time_width(score, next);
    if width > 0. { width + 5. } else { 0. }
}
