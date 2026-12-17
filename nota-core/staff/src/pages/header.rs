use super::*;

fn header_ident() -> Identity {
    Identity {
        kind: IdentityKind::Header,
        id: None,
        pass: None,
        verse: None,
        edge: None,
        measure: None,
        also: None,
        end: None,
        slot: None,
    }
}

/// `split(/\r?\n/)`
fn split_lines(s: &str) -> Vec<&str> {
    let parts: Vec<&str> = s.split('\n').collect();
    let n = parts.len();
    parts.into_iter().enumerate().map(|(i, p)| if i + 1 < n { p.strip_suffix('\r').unwrap_or(p) } else { p }).collect()
}

/// 一页的页眉（credit）逐行排好：落笔点与墨迹上下沿（`headerLines`）。`footer`：页脚那几条，不做 Sibelius 整块重排的检测
pub(super) fn header_lines(
    score: &StaffLayout,
    credits: &[&ScoreCredit],
    top_margin: f64,
    page_height: f64,
    page_width_tenths: f64,
    footer: bool,
) -> Vec<HeadLine> {
    let mc = score.mc;
    let credit_max_y = if !credits.is_empty() { js_max_of(credits.iter().map(|c| c.y)) } else { 0.0 };
    let reanchor_top = !footer && !credits.is_empty() && page_height - credit_max_y > page_height / 2.0;
    let title_credit = credits.iter().find(|c| c.y == credit_max_y);
    let title_font_sz = match title_credit {
        Some(c) if c.font_size > 0.0 => c.font_size / score.scaling,
        _ => 20.0,
    };
    let max_credit_size = credits.iter().fold(0.0, |a, c| js::max(a, c.font_size));
    let mut head_lines: Vec<HeadLine> = Vec::new();
    for cr in credits {
        let justify = match cr.justify {
            Lcr::Right => "right",
            Lcr::Center => "center",
            Lcr::Left => "left",
        };
        let role = header_role_of_credit(
            cr.r#type.as_deref(),
            Some(justify),
            max_credit_size > 0.0 && cr.font_size == max_credit_size,
        );
        let hf = role.and_then(|r| score.options.header_fonts.get(r.as_str()));
        let hf_size = hf.and_then(|h| h.size).filter(|v| *v != 0.0 && !v.is_nan());
        let fnt_sz = if let Some(sz) = hf_size {
            sz / score.scaling
        } else if cr.font_size > 0.0 {
            cr.font_size / score.scaling
        } else {
            20.0
        };
        let family = match &cr.family {
            Some(f) => f.clone(),
            None if cr.font_size > 0.0 => score.options.word_font.clone(),
            None => "PingFang SC".to_string(),
        };
        let base = Font { family, size: fnt_sz, bold: cr.bold.unwrap_or(false), italic: false };
        let font = header_role_font(hf, fnt_sz, &base);
        let anchor_x = if cr.x > 0.0 { cr.x } else { page_width_tenths / 2.0 };
        let line_h = fnt_sz * 1.2;
        let lines = split_lines(&cr.text);
        let first = font.char_bound(mc, lines[0]);
        let last = font.char_bound(mc, lines[lines.len() - 1]);
        let nl = (lines.len() - 1) as f64;
        let vshift = match cr.valign.as_deref() {
            Some("top") => -first.top,
            Some("middle") => -(first.top + last.bottom + nl * line_h) / 2.0,
            Some("bottom") => -last.bottom - nl * line_h,
            _ => 0.0,
        };
        let base_y =
            (if reanchor_top { top_margin + title_font_sz + (credit_max_y - cr.y) } else { page_height - cr.y })
                + vshift;
        let block_w =
            if cr.justify == Lcr::Right { js_max_of(lines.iter().map(|l| font.measure_text(mc, l))) } else { 0.0 };
        for (li, line) in lines.iter().enumerate() {
            let mut tf = Node::text(*line, font.clone());
            tf.id = Some(header_ident());
            let mut x = anchor_x;
            let w = font.measure_text(mc, line);
            if cr.justify == Lcr::Center {
                x -= w / 2.0;
            } else if cr.justify == Lcr::Right {
                x -= block_w;
            }
            let y = base_y + li as f64 * line_h;
            tf.m = Matrix33::from_affine([1.0, 0.0, 0.0, 1.0, x, y]);
            let cb = font.char_bound(mc, line);
            head_lines.push(HeadLine { tf, x, y, ink_top: cb.top, ink_bottom: cb.bottom });
        }
    }
    // 页眉整块不得高过上边距
    let over = top_margin - js_min_of(std::iter::once(f64::INFINITY).chain(head_lines.iter().map(|h| h.y + h.ink_top)));
    if over > 0.0 {
        for h in &mut head_lines {
            h.tf.m = Matrix33::from_affine([1.0, 0.0, 0.0, 1.0, h.x, h.y + over]);
            h.y += over;
        }
    }
    head_lines
}

pub(super) fn draw_frames(
    score: &StaffLayout,
    items: Vec<FrameItem>,
    lf: &[LayoutFrame],
    left_margin: f64,
    top_margin: f64,
    page_height: f64,
    page_width_tenths: f64,
    footers: &[usize],
) -> Vec<Node> {
    let mut pages: Vec<Node> = Vec::new();
    for (data, it) in items.into_iter().zip(lf) {
        let s = data.system;
        if it.new_page || pages.is_empty() {
            pages.push(Node::group());
        }
        let page = pages.last_mut().expect("刚建");
        let crs: Vec<&ScoreCredit> = data.credits.iter().map(|&c| &score.credits[c]).collect();
        for h in header_lines(score, &crs, top_margin, page_height, page_width_tenths, false) {
            page.push(h.tf);
        }
        let mut sys_grp = data.group;
        sys_grp.m = Matrix33::from_affine([
            1.0,
            0.0,
            0.0,
            1.0,
            left_margin + score[s].left_margin,
            top_margin + it.ypos + data.top_y + data.music_y_offset,
        ]);
        page.push(sys_grp);
    }
    // 页脚：照原坐标画在各自那一页
    for (p, pg) in pages.iter_mut().enumerate() {
        let own: Vec<&ScoreCredit> =
            footers.iter().map(|&c| &score.credits[c]).filter(|c| c.page == p as f64).collect();
        for h in header_lines(score, &own, top_margin, page_height, page_width_tenths, true) {
            pg.push(h.tf);
        }
    }
    pages
}
