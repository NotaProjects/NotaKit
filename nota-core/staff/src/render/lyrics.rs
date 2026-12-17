use super::*;

// -----------------------------------------------------------------------
// drawLrc（render.cpp::drawLrc）

fn draw_lrc_hyphen(score: &StaffLayout, l: crate::model::LyricId, container: &mut Node, mif_xpos: f64, env: &Env) {
    let eng = &score.options;
    let lrc = &score[l];
    let next = &score[lrc.next.expect("有下一音节")];
    let mif_l = score[lrc.measure].measure_info;
    let mif_r = score[next.measure].measure_info;

    let left = lrc.x + lrc.x_offset + lrc.width;
    let mut r = next.x + next.x_offset;
    if mif_r != mif_l {
        if score[mif_l].system != score[mif_r].system {
            r = score.sys_width(score[mif_r].system.expect("小节在系统里")) - mif_xpos;
        } else {
            r += score.measure_xpos(mif_r) - mif_xpos;
        }
    }
    let cx = (left + r) / 2.0;
    let hyp = if eng.chinese_hyphen { "—" } else { "-" };
    let hyp_w = lrc.font.measure_text(env.mc, hyp);
    container.push(text_item(hyp, lrc.font.clone(), BLACK, cx - hyp_w / 2.0, -lrc.y, false, env));
}

/// 画歌词与段号。不走简谱用的 `nota_scene::syllable::lyric`（三段量宽、画时按主体居中的歌词节点）：五线谱的对齐在排版期就折进了
/// `x_offset`（`lyric_update_width`，还认 MusicXML 的左 / 右对齐与符头宽），这里只照笔位画一串普通文字；
/// 另有歌本档的 `musicpp_hwid_glyphs`（半宽标点不换字形、只把墨迹摆到格中心）与段号固定偏移（`verse_label_by_ink` 关时），
/// 套简谱那份节点会改掉现有成品的笔位。
pub fn draw_lrc(score: &StaffLayout, container: &mut Node, data: PmId, sub_staff: usize, env: &Env) {
    let eng = &score.options;
    let mif_xpos = score.pm_xpos(data);
    for &l in &score[data].lyrics {
        if score.lyric_staff(l) != sub_staff as f64 {
            continue;
        }
        let lrc = &score[l];
        if lrc.empty() {
            continue;
        }
        let x = lrc.x;
        if x < 0.0 {
            continue;
        }

        if !lrc.end() && lrc.next.is_some() {
            draw_lrc_hyphen(score, l, container, mif_xpos, env);
        }

        let text = lrc.text();
        let mut t = text_item(&text, lrc.font.clone(), BLACK, x + lrc.x_offset, -lrc.y, false, env);
        t.id = Some(Identity {
            id: Some(score[lrc.chord].id),
            verse: Some(lrc.verse as u32),
            ..ident(IdentityKind::Syllable)
        });
        // 标点挤压：`widthInfo` 量的就是挤压后的宽度，绘制拿同一串笔位
        let chars: Vec<char> = text.chars().collect();
        if chars.len() > 1 {
            let run = lrc.font.run(env.mc, &text, lrc.compress);
            let xs = if eng.musicpp_hwid_glyphs && lrc.compress == CompressMode::Halfwidth {
                // 不把标点换成 ASCII：只将其墨迹中心摆到 `halt` 实测得到的那个 advance 格中心
                run.xs
                    .iter()
                    .enumerate()
                    .map(|(i, &x0)| {
                        let ch = chars[i].to_string();
                        if punct_class(&ch) == PunctClass::None {
                            return x0;
                        }
                        let x1 = run.xs.get(i + 1).copied().unwrap_or(run.width);
                        let ink = lrc.font.char_bound(env.mc, &ch);
                        (x0 + x1) / 2.0 - (ink.left + ink.right) / 2.0
                    })
                    .collect()
            } else {
                run.xs
            };
            t.text_mut().char_xs = Some(xs);
        }
        container.push(t);

        let prefix = lrc.prefix();
        if !prefix.is_empty() {
            let cnt = prefix.encode_utf16().count() as f64;
            // 段号（源里带的 `verse_label` 与自动补的同一种画法）按墨迹摆：右缘离首字左缘留 0.3 字号；
            // 歌本关掉 `verse_label_by_ink`，照 musicpp 的固定偏移
            let px = if eng.verse_label_by_ink {
                x + lrc.x_offset - lrc.font.run(env.mc, &prefix, lrc.compress).width - lrc.font.size * 0.3
            } else {
                x - (40.0 + (cnt - 2.0) * 12.0)
            };
            container.push(text_item(&prefix, lrc.font.clone(), BLACK, px, -lrc.y, false, env));
        }
    }
}

// -----------------------------------------------------------------------
// drawHarmony（render.cpp::drawHarmony）

fn harmony_segs(score: &StaffLayout, h: HarmId) -> Vec<HarmonySeg> {
    let side = accidental_side(score);
    if score.options.chord_plain {
        chord_text_segs(&score[h].as_plain_text(side), true, side)
    } else {
        score.harmony_as_text(h, side)
    }
}

/// 一个和弦符号画出来的宽（同 `drawHarmony` 的字体与分段），谱表上方文字避让用。
/// 照原 C++ 工程 `TextBlock::width`：上/下标按 0.75 缩放后的宽（`harmony_width` 逐段乘缩放）；按未缩放算，A(sus4) 这类长上标整体左偏。
pub fn harmony_width_of(score: &StaffLayout, h: HarmId) -> f64 {
    let eng = &score.options;
    let fontsz = eng.harmony_size / if score.scaling > 0.0 { score.scaling } else { 0.45 };
    let segs = harmony_segs(score, h);
    harmony_width(&segs, &Font::new(eng.word_font.as_str(), fontsz), &Font::new("Bravura Text", fontsz), &score.env())
}

pub fn draw_harmony(
    score: &StaffLayout,
    container: &mut Node,
    data: PmId,
    sub_staff: usize,
    scaling: f64,
    mixed: bool,
    env: &Env,
) {
    let eng = &score.options;
    let fontsz = eng.harmony_size / if scaling > 0.0 { scaling } else { 0.45 };
    let word_font = Font::new(eng.word_font.as_str(), fontsz);
    // SMuFL csym 升降号 / 质量记号必须用真实的 "Bravura Text"（同字号）：它与 Bravura 的逐字形比例并不统一，
    // 不能拿 Bravura 整体乘 0.8 代替
    let music_font = Font::new("Bravura Text", fontsz);
    // 整小节休止的混排小节，offset==0 的和弦标记右移 15
    let pm = &score[data];
    let measure_rest = mixed && pm.chords.len() == 1 && score[pm.chords[0]].measure_rest;
    for &h in &pm.harmonies {
        let hl = &score[h];
        if hl.staff() != sub_staff as f64 {
            continue;
        }
        let mixed_offset_for_rest =
            if measure_rest && hl.offset.compare_to(&Fraction::int(0.0)) == 0 { 15.0 } else { 0.0 };
        // 双排和弦：上排与本条同一横坐标；只有上排的主和弦（空串）不画
        for (k, y) in [((!hl.blank()).then_some(h), hl.y), (hl.upper, hl.upper.map_or(0.0, |u| score[u].y))] {
            let Some(k) = k else { continue };
            let segs = harmony_segs(score, k);
            let width = harmony_width(&segs, &word_font, &music_font, env);
            let mut grp = layout_harmony_segs(&segs, &word_font, &music_font, BLACK, env);
            grp.m = Matrix33::from_affine([
                1.0,
                0.0,
                0.0,
                1.0,
                hl.x - width / 2.0 + 6.5 + mixed_offset_for_rest,
                -y + word_font.metrics(env.mc).descent,
            ]);
            container.push(grp);
        }
    }
}
