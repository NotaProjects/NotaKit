use super::*;

// drawNotesNormal（render.cpp:953 drawNotesNormal + drawChord stem/flag）

/// 一个和弦的符头、休止、符干、符尾：画进懒建的组（`chordGroup`），有东西画才有
pub(super) fn draw_chord_normal(
    score: &StaffLayout,
    md: PmId,
    c: ChordId,
    sub_staff: usize,
    env: &Env,
) -> Option<Node> {
    let eng = &score.options;
    let fs = eng.music_font.size;
    let meta = score.meta;
    let ch = &score[c];
    if !ch.visible() {
        if ch.placeholder {
            return None;
        }
        let n = *ch.notes.iter().find(|&&n| score.note_staff(n) == sub_staff)?;
        let mut g = chord_group(ch.id);
        let mi = &score[score[md].measure_info];
        let (x, w) = if ch.measure_rest {
            ((mi.data_pos + mi.data_end) / 2., (mi.data_end - mi.data_pos - 20.).max(12.))
        } else {
            (score[n].x + 6., 12.)
        };
        // 把留白范围放在子节点，保留音符组的谱表坐标原点。
        let mut area = Node::group();
        nota_scene::scene::build::blank_position(&mut area, x, 20., w, 26.);
        g.add_class("blank-position");
        g.push(area);
        let mut d = Map::new();
        d.insert("cx".into(), Value::from(x));
        g.data = Some(d);
        return Some(g);
    }
    // 懒建的和弦组：头一回要画东西时才建
    let mut cg: Option<Node> = None;
    macro_rules! grp {
        () => {
            cg.get_or_insert_with(|| chord_group(ch.id))
        };
    }

    let mif = score[md].measure_info;
    let mut heads = Vec::new();
    let mut head_l = f64::INFINITY;
    let mut head_r = f64::NEG_INFINITY;
    for &n in &ch.notes {
        if score.note_staff(n) != sub_staff {
            continue;
        }
        if !score.note_visible(n) {
            continue;
        }
        let code = score.note_symbol(n);
        let mut x: f64;
        let cue = score.note_size(n) == 1.0 || ch.cue() || ch.grace();
        let scale = if ch.grace() {
            eng.grace_size
        } else if cue {
            eng.cue_size
        } else {
            1.0
        };

        // 并过的多小节休止那一小节只剩一个休止
        if ch.rest() && score[mif].multi_rest > 1.0 {
            draw_multi_rest(grp!(), score, mif, env);
            head_l = score[mif].data_pos;
            head_r = score[mif].data_end;
            continue;
        }
        if ch.measure_rest {
            let end_pos = score.measure_get_ent_pos(mif, &score[mif].dur);
            x = (score[mif].data_pos + end_pos) / 2.0 - 7.0;
        } else {
            x = score[n].x;
            if cue {
                x = score.chord_stem_x(c);
                if !score.note_right_side(n) {
                    x -= smufl_width(meta, &code) * scale;
                }
                if ch.note_type().compare_to(&f4()) >= 0 {
                    x += 5.0;
                }
            }
            if x < 0.0 {
                continue;
            }
        }

        let mut y = score.note_cy(n);
        if is_glyph(&code, "restWhole") {
            y -= 10.0;
        }

        if scale != 1.0 {
            add_smufl_scaled(grp!(), &code, x, y, fs, scale, scale, env);
        } else {
            add_smufl(grp!(), &code, x, y, fs, env);
        }
        if let Some(id) = score[n].note.map(|note| note.id.0).filter(|&id| id != 0) {
            let center = x + smufl_width(meta, &code) * scale / 2.;
            heads.push(serde_json::json!({"id": id, "x": center, "y": y}));
        }
        head_l = js::min(head_l, x);
        head_r = js::max(head_r, x + smufl_width(meta, &code) * scale);
        // 倚音不进 NoteEntry，加线在这里按它自己的小号符头补画
        if ch.grace() && !ch.rest() {
            let mut leg = LegerLayout::default();
            leg.add_note(score.note_line(n), x, x + smufl_width(meta, &code) * scale);
            for &(ledger_line, [lx1, lx2]) in &leg.ranges {
                let ly = -ledger_line * 5.0;
                add_line(grp!(), lx1 - 3.0 * scale, ly, lx2 + 3.0 * scale, ly, eng.line_widths.leger);
            }
        }
    }

    // 跨谱表的和弦，这一行谱只画符干、没有符头：按别的谱行上的符头取
    if head_r.partial_cmp(&head_l) != Some(std::cmp::Ordering::Greater) {
        for &n in &ch.notes {
            if !score.note_visible(n) || ch.measure_rest || score[n].x < 0.0 {
                continue;
            }
            head_l = js::min(head_l, score[n].x);
            head_r = js::max(head_r, score[n].x + score.head_width(n));
        }
    }
    let head = (head_r > head_l).then(|| (head_l + head_r) / 2.0);
    // 和弦组的 `data` 记符头中心 `cx`：各个返回口都经 `finish` 补上
    let finish = |mut cg: Option<Node>| -> Option<Node> {
        if let (Some(g), Some(cx)) = (cg.as_mut(), head) {
            let mut d = Map::new();
            d.insert("cx".into(), Value::from(cx));
            if heads.len() == 1 {
                d.insert("noteId".into(), heads[0]["id"].clone());
            }
            if !heads.is_empty() {
                d.insert("heads".into(), Value::Array(heads));
            }
            if !ch.rest() {
                if let Some(&n) = ch.notes.iter().find(|&&n| score.note_staff(n) == sub_staff && score.note_visible(n))
                {
                    d.insert("cy".into(), Value::from(score.note_cy(n)));
                }
            }
            g.data = Some(d);
        }
        cg
    };

    // stem and flag (skip rests, whole notes, half notes with beams)
    if ch.rest() {
        return finish(cg);
    }
    // 单音震音：tremolo1–4 字形压在符干 3/5 处；全音符没有符干，斜线照原谱自己画（见 draw_whole_tremolo）
    let strokes = ch.tremolo;
    let tremolo = match strokes {
        Some(s) if s != 0.0 && !s.is_nan() => {
            let names = ["tremolo1", "tremolo2", "tremolo3", "tremolo4"];
            gs(names[(js::min(4.0, s) - 1.0) as usize])
        }
        _ => String::new(),
    };
    if ch.note_type().compare_to(&f4()) >= 0 {
        if !tremolo.is_empty() && head_r > head_l {
            let strokes = strokes.unwrap_or(0.0);
            // 全音符的 `stemUp` 没按音高算过：离中线最远的音在中线之上就朝下
            let ys: Vec<f64> = ch.notes.iter().map(|&n| score.note_cy(n) - score.pm_staff_y(md, sub_staff)).collect();
            let up = 20.0 - js_min_of(ys.iter().copied()) <= js_max_of(ys.iter().copied()) - 20.0;
            let cy = if up { js_max_of(ys.iter().copied()) - 10.0 } else { js_min_of(ys.iter().copied()) + 10.0 };
            draw_whole_tremolo(grp!(), js::min(4.0, strokes), head_r + 2.5, cy);
        }
        return finish(cg); // whole: no stem
    }

    let sx = score.chord_stem_x(c);
    let sy = score.chord_stem_y(c) - score.pm_staff_y(md, sub_staff);
    // 符干末端含 stemExtra（跨谱表符杠延伸符干以接到符杠）
    let extra = if ch.stem_up { -ch.stem_extra } else { ch.stem_extra };
    let ty = score.chord_tail_y(c, true) + extra - score.pm_staff_y(md, sub_staff);

    // flag (only if unbeamed)
    if ch.beams.is_empty() {
        let flag_code = ch.tail_sym(ch.stem_up);
        if !flag_code.is_empty() {
            let scale = if ch.grace() {
                eng.grace_size
            } else if ch.cue() || ch.notes.iter().any(|&n| score.note_size(n) == 1.0) {
                eng.cue_size
            } else {
                1.0
            };
            // 按 SMuFL 锚点接到符干末端（`stemUpNW` / `stemDownSW`）
            let anc = get_anchor(meta, &flag_code);
            let pick = |name: &str| anc.and_then(|a| a.get(name).copied());
            let a = (if ch.stem_up { pick("stemUpNW") } else { pick("stemDownSW") }).unwrap_or([0.0, 0.0]);
            let sp = (fs / 4.0) * scale;
            let fx = sx - a[0] * sp;
            let fy = ty + a[1] * sp;
            if scale != 1.0 {
                add_smufl_scaled(grp!(), &flag_code, fx, fy, fs, scale, scale, env);
            } else {
                add_smufl(grp!(), &flag_code, fx, fy, fs, env);
            }
            // 短倚音（`<grace slash="yes">`）：符尾上那道斜线
            if ch.grace() {
                let p0 = if ch.stem_up { pick("graceNoteSlashSW") } else { pick("graceNoteSlashNW") };
                let p1 = if ch.stem_up { pick("graceNoteSlashNE") } else { pick("graceNoteSlashSE") };
                if let (Some(p0), Some(p1)) = (p0, p1) {
                    add_line(
                        grp!(),
                        fx + p0[0] * sp,
                        fy - p0[1] * sp,
                        fx + p1[0] * sp,
                        fy - p1[1] * sp,
                        eng.line_widths.stem,
                    );
                }
            }
        }
    }

    add_line(grp!(), sx, sy, sx, ty, eng.line_widths.stem);
    // 符干上离符头 3/5 处
    if !tremolo.is_empty() {
        draw_tremolo(grp!(), score, &tremolo, sx, sy + (ty - sy) * 0.6, fs, env);
    }
    finish(cg)
}
