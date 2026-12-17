use super::*;

/// 标题/词曲信息按页面重排：标题、副标题、经文居中，作词/作曲等署名逐行**靠右**、右缘对版心右缘（同简谱档），
/// 堆叠在标题下方。源谱版面档的页眉带原图位置时不走这里（`finish_mixed_score` 的 `placed_header`），照原样排、
/// 字号以谱里量的为准，不让样式的页眉角色字号盖掉。
pub(super) fn auto_layout_header(score: &mut StaffLayout) {
    if !score.score.header_visible() {
        score.credits.clear();
        return;
    }
    let d = &score.defaults;
    let (page_width, page_height, right_margin) = (d.page_width, d.page_height, d.right_margin);
    let cx = page_width / 2.0;
    // credit 字号是 pt（画时除 scaling），纵向累积在 tenths 里，得换算
    let scaling = score.scaling;
    let tenths = |pt: f64| pt / scaling;
    // 页眉字号：设置面板「页眉」一组给了就用，没给按出厂 20 / 11
    let hf = &score.options.header_fonts;
    let size_of = |k: &str| hf.get(k).and_then(|f| f.size);
    let title_fs = size_of("title").unwrap_or(AUTO_TITLE_FS);
    let credit_fs = size_of("credit").unwrap_or(AUTO_CREDIT_FS);
    let subtitle_fs = size_of("subtitle").unwrap_or(credit_fs);
    let scripture_fs = size_of("scripture").unwrap_or(credit_fs);
    let mut creds: Vec<ScoreCredit> = Vec::new();
    let mut y_top = d.top_margin + 8.0; // 自上边距向下累积基线
    let title = score.title();
    let credit = |text: &str, ty: Option<String>, x: f64, y: f64, justify: Lcr, font_size: f64| ScoreCredit {
        page: 0.0,
        text: text.to_owned(),
        r#type: ty,
        x,
        y,
        justify,
        font_size,
        family: None,
        bold: None,
        valign: None,
    };
    if !title.is_empty() {
        y_top += tenths(title_fs);
        creds.push(credit(&title, Some("title".into()), cx, page_height - y_top, Lcr::Center, title_fs));
        y_top += tenths(title_fs) * 0.4;
    }
    // 标题下依次：副标题 → 题下经文（居中小字）→ 其余 credit（靠右），各自按原顺序
    let mut push = |creds: &mut Vec<ScoreCredit>, text: &str, ty: Option<String>, fs: f64, right: bool| {
        y_top += tenths(fs) * 1.3;
        creds.push(credit(
            text,
            ty,
            if right { page_width - right_margin } else { cx },
            page_height - y_top,
            if right { Lcr::Right } else { Lcr::Center },
            fs,
        ));
    };
    if let Some(text) = score.score.subtitle.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        push(&mut creds, text, Some("subtitle".into()), subtitle_fs, false);
    }
    // 标题已按 `score.title` 排了：credit 里的标题那条不再排第二遍
    let norm = |t: &str| -> String { t.chars().filter(|&c| !js::is_space(c)).collect() };
    let rest: Vec<ScoreCredit> = score
        .credits
        .iter()
        .filter(|c| {
            !c.text.is_empty()
                && !(!title.is_empty() && (c.r#type.as_deref() == Some("title") || norm(&c.text) == norm(&title)))
        })
        .cloned()
        .collect();
    for c in &rest {
        if c.r#type.as_deref() == Some("subtitle") {
            push(&mut creds, &c.text, c.r#type.clone(), subtitle_fs, false);
        }
    }
    for t in &score.scripture {
        push(&mut creds, t, Some("scripture".into()), scripture_fs, false);
    }
    for c in &rest {
        if c.r#type.as_deref() != Some("subtitle") {
            push(&mut creds, &c.text, c.r#type.clone(), credit_fs, true);
        }
    }
    for line in score.score.credits() {
        push(&mut creds, &line, Some("credit".into()), credit_fs, true);
    }
    score.credits = creds;
}

/// 自动铺排的谱：连音的音符全在同一组符杠下、符干同向时，数字放到符杠那一端、不画方括号。
/// 缺省放在符头一侧带括号，会和同在那一侧的延音线/圆滑线挤成一团。放到上方的连音数字要算进混排简谱层的抬高
/// （`calcMixedStaffY`），否则压简谱的减时线。带坐标的原文不走这条，照旧对齐原 C++ 工程。
pub(super) fn auto_place_tuplets(score: &mut StaffLayout) {
    for p in part_ids(score) {
        let groups: Vec<BeamId> = score[p].measures.iter().flat_map(|&md| score[md].beams.iter().copied()).collect();
        for k in 0..score[p].tuplets.len() {
            let t = score[p].tuplets[k];
            let tp = &score[t];
            if tp.notes.start_note.is_none() || tp.notes.end_note.is_none() || tp.bracket.is_some() {
                continue;
            }
            let chl = score.tuplet_start_chord(t);
            let chr = score.tuplet_end_chord(t);
            let Some(&g) =
                groups.iter().find(|&&bg| score[bg].chords.contains(&chl) && score[bg].chords.contains(&chr))
            else {
                continue;
            };
            if score[g].double_dir {
                continue;
            }
            let cs = &score[g].chords;
            let il = cs.iter().position(|&c| c == chl).expect("在组里");
            let ir = cs.iter().position(|&c| c == chr).expect("在组里") + 1;
            let span: &[ChordId] = if ir > il { &cs[il..ir] } else { &[] };
            let up = score[chl].stem_up;
            if span.iter().any(|&c| !score[c].rest() && score[c].stem_up != up) {
                continue;
            }
            score[t].span.above = up;
            score[t].bracket = Some(false);
        }
    }
}
