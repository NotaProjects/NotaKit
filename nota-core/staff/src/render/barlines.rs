use super::*;

// -----------------------------------------------------------------------
// drawBarlineItem

/// 五线谱的小节线样式 → 公共小节线的 spec。
fn bar_glyph_spec(style: BarGlyph) -> BarlineSpec {
    let s = match style {
        BarGlyph::Single => None,
        BarGlyph::Double => Some(BarStyle::LightLight),
        BarGlyph::HeavyHeavy => Some(BarStyle::HeavyHeavy),
        BarGlyph::Final => Some(BarStyle::LightHeavy),
        BarGlyph::ReverseFinal => Some(BarStyle::HeavyLight),
        BarGlyph::None => Some(BarStyle::NoStyle),
    };
    BarlineSpec { style: s, repeat_backward: false, repeat_forward: false }
}

/// 整组小节线右缘对齐到 x（向左生长），与谱线右端接齐。返回墨迹宽。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_barline_item(
    score: &StaffLayout,
    container: &mut Node,
    style: BarGlyph,
    x: f64,
    top: f64,
    bot: f64,
    rep_for_back: bool,
    tag: Option<&Identity>,
) -> f64 {
    let lw = &score.options.line_widths;
    let spec = if rep_for_back {
        BarlineSpec { style: None, repeat_backward: true, repeat_forward: true }
    } else {
        bar_glyph_spec(style)
    };
    let bar = BarlineGlyph::new(
        &spec,
        false,
        &BarlineStyle {
            top,
            bot,
            light: lw.light_barline,
            heavy: lw.heavy_barline,
            gap: Some(score.options.barline_dist),
            dot_radius: None,
            dots: Some(false),
            color: BLACK,
        },
    );
    if bar.lines.is_empty() {
        return 0.0;
    }
    let w = bar.ink_right() - bar.ink_left();
    let dx = x - w - bar.ink_left();
    let lines = bar.lines.clone();
    let mut items = bar.items;
    for i in lines {
        let mut l = std::mem::replace(&mut items[i], Node::group());
        // 混排的线一律写绝对端点（x = 0）
        let cx = l.x() + dx;
        l.set_x(0.0);
        let ls = l.line_mut();
        ls.p0 = Point::new(cx, ls.p0.y);
        ls.p1 = Point::new(cx, ls.p1.y);
        if let Some(t) = tag {
            l.id = Some(t.clone());
        }
        container.push(l);
    }
    w
}

/// 反复双点。主谱画两个 repeatDot（第 2、3 间），混排谱在上方简谱层再画一组缩小版。
fn draw_repeat_dots(score: &StaffLayout, container: &mut Node, sys: SysId, x: f64, env: &Env) {
    let eng = &score.options;
    let s = &score[sys];
    let dot = gs("repeatDot");
    for i in 0..s.staves.len() {
        let st = &s.staves[i];
        if !st.staff_visible {
            continue;
        }
        let y0 = s.ypos(i);
        for band in &st.bands {
            let yoff = band.offset;
            let sc = eng.mix_staff_height / 40.0;
            let fs = eng.music_font.size;
            add_smufl_scaled(container, &dot, x, y0 + yoff + 15.0 * sc, fs, sc, sc, env);
            add_smufl_scaled(container, &dot, x, y0 + yoff + 25.0 * sc, fs, sc, sc, env);
        }
        add_smufl(container, &dot, x, y0 + 15.0, eng.music_font.size, env);
        add_smufl(container, &dot, x, y0 + 25.0, eng.music_font.size, env);
    }
}

// -----------------------------------------------------------------------
// drawBarline

pub(super) fn draw_barline(score: &StaffLayout, container: &mut Node, sys: SysId, env: &Env) {

    let eng = &score.options;
    let s = &score[sys];
    // 同组只印一次，简五对照以最上方的简谱带为准。
    if !eng.hide_bar_number {
        let Some(k) = s.staves.iter().position(|st| st.staff_visible) else { return };
        let top = s.staves[k].bands.first().map_or(0., |b| b.top);
        let mut lane = crate::model::MarkLane::new(score.sys_staff_skyline(sys, k, false).above, 14. - top);
        for &e in &score[s.staves[k].part()].endings {
            if score.sys_overlap(sys, &score[e].span) {
                let ep = ending_place(score, e, sys, score.mixed);
                lane.reserve(ep.left, ep.right, 50. - ep.y_pos.unwrap_or_default());
            }
        }
        let mut font = Font::new(eng.word_font.as_str(), 14.);
        font.italic = true;
        for &mid in &s.measures {
            let m = &score[mid];
            if m.show_bar_number && !m.number.is_empty() {
                let x = score.measure_xpos(mid);
                let y = s.ypos(k) - lane.edge(x, x + font.measure_text(env.mc, &m.number)) - 6.;
                let mut item = text_item(&m.number, font.clone(), BLACK, x, y, false, env);
                item.add_class("bar-number");
                container.push(item);
            }
        }
    }
    if eng.hides("barlines") { return; }
    let mut styles: Vec<Option<BarGlyph>> = Vec::new();
    let mut xpos: Vec<f64> = Vec::new();

    let m0 = s.measures[0];
    styles.push(None);
    xpos.push(score.measure_xpos(m0) + score[m0].left_barline_pos);

    for idx in 0..s.measures.len() {
        let mid = s.measures[idx];
        let m = &score[mid];
        let mut dx = 0.0;
        if idx + 1 < s.measures.len() {
            dx = -score[s.measures[idx + 1]].sib_key_offset;
        }
        styles.push(Some(m.right_barline.unwrap_or(BarGlyph::Single)));
        xpos.push(score.measure_xpos(mid) + m.width + dx);
    }

    let n = xpos.len();
    if s.time_change_width > 0.0 {
        xpos[n - 1] -= s.time_change_width + 5.0;
    }
    if s.key_change_width > 0.0 {
        xpos[n - 1] -= s.key_change_width + 5.0;
    }

    // merge left barlines into styles array（左 Final 与右 Final 合并成 light-heavy-light 的双向反复）
    let mut light_heavy_light: HashSet<usize> = HashSet::new();
    for idx in 0..s.measures.len() {
        let m = &score[s.measures[idx]];
        if let Some(lb) = m.left_barline {
            let orig = styles[idx];
            if orig.is_none() || orig == Some(BarGlyph::Single) {
                styles[idx] = Some(lb);
            } else if orig == Some(BarGlyph::Final) {
                light_heavy_light.insert(idx);
            }
        }
    }

    let grps = score.sys_barline_groups(sys);

    for i in 0..styles.len() {
        let Some(st) = styles[i] else { continue };
        let rep = light_heavy_light.contains(&i);
        let x = xpos[i] + if rep { 15. } else { 0. };
        let mut width = 0.0;
        // 这条小节线的身份：系统开头那条是首小节之前，其余是第 i 小节（系统内从 1 数）之后
        let tag = if i == 0 {
            Identity {
                measure: Some(score[s.measures[0]].source_index() as u32),
                edge: Some(Edge::Before),
                ..ident(IdentityKind::Barline)
            }
        } else {
            Identity {
                measure: Some(score[s.measures[i - 1]].source_index() as u32),
                edge: Some(Edge::After),
                ..ident(IdentityKind::Barline)
            }
        };

        for &(first, last) in &grps {
            let stb = &s.staves[last];
            let inset = if eng.single_line { 10. } else { 0. };
            let top = s.ypos(first) + inset;
            let bot = s.ypos(last) + stb.height() - inset;

            // 每个谱表组独立取高。贯通组的五线谱小节线已覆盖组内下方的数字层。
            let bands = &s.staves[first].bands;
            if let (Some(a), Some(b)) = (bands.first(), bands.last()) {
                let mix_top = top + a.bar_top;
                let mix_bot = top + b.offset + eng.mix_staff_height;
                draw_barline_item(score, container, st, x, mix_top, mix_bot, rep, Some(&tag));
            }
            width = draw_barline_item(score, container, st, x, top, bot, rep, Some(&tag));
        }

        let mid = i + s.first_measure;
        if i < styles.len() - 1 && mid < score.measures.len() && score.measures[mid].forward {
            draw_repeat_dots(score, container, sys, x + 7.0, env);
        }
        if i > 0 && mid > 0 && score.measures[mid - 1].backward {
            draw_repeat_dots(score, container, sys, x - (width + 7.0), env);
        }
    }

    // connecting left vertical line
    if s.visible_staves() > 1 {
        add_line(container, 0.5, 0.0, 0.5, s.height(), 1.0);
    }
}

// -----------------------------------------------------------------------
// drawPartGroups

pub(super) fn draw_part_groups(score: &StaffLayout, container: &mut Node, sys: SysId, env: &Env) {
    let eng = &score.options;
    let s = &score[sys];
    for grp in &score.part_groups {
        if grp.symbol == GroupSymbol::None {
            continue;
        }
        let (first, last) = score.sys_visible_staves_of(sys, grp);
        if first < 0 {
            continue;
        }
        let (first, last) = (first as usize, last as usize);
        let y0 = s.ypos(first);
        let y1 = s.ypos(last) + s.staves[last].height();

        let left = -grp.symbol.inset();
        if grp.symbol == GroupSymbol::Bracket {
            let lw = 5.0;
            let bx = left + lw / 2.0;
            add_line(container, bx, y0 - 5.0, bx, y1 + 5.0, lw);
            add_smufl(container, &gs("bracketTop"), -10.0, y0 - 4.0, eng.music_font.size, env);
            add_smufl(container, &gs("bracketBottom"), -10.0, y1 + 4.0, eng.music_font.size, env);
        } else if grp.symbol == GroupSymbol::Brace {
            let scale_x = 3.0;
            let scale_y = (y1 - y0) / 40.0;
            add_smufl_scaled(container, &gs("brace"), left, y1, eng.music_font.size, scale_x, scale_y, env);
        }
    }
}
