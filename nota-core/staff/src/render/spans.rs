use super::*;

fn draw_arc(
    score: &StaffLayout,
    container: &mut Node,
    e: crate::model::ArcEnds,
    notes: &crate::model::SpanNotes,
    mark_id: Option<nota_score::MarkId>,
    tie: bool,
    env: &Env,
) {
    let mut arc = slur_tie(
        ArcKind::Slur,
        Point::new(e.plx, e.ply),
        Point::new(e.prx, e.pry),
        &mixed_slur_style(e.above),
        env,
    );
    if let (Some(a), Some(b)) = (notes.start_note, notes.end_note) {
        arc.id = Some(Identity {
            id: Some(score[score[a].chord].id),
            end: Some(score[score[b].chord].id),
            ..ident(IdentityKind::Slur)
        });
        let data = arc.data.get_or_insert_with(Default::default);
        if let Some(id) = mark_id {
            data.insert("markId".into(), id.0.into());
        }
        if tie {
            if let (Some(from), Some(to)) = (score[a].note, score[b].note) {
                data.insert("noteId".into(), from.id.0.into());
                data.insert("endNoteId".into(), to.id.0.into());
            }
        }
    }
    container.push(arc);
}

pub(super) fn draw_tied(
    score: &StaffLayout,
    sys: SysId,
    container: &mut Node,
    obj: TiedId,
    force_nota: Option<Notation>,
    env: &Env,
) {
    if let Some(e) = score.tied_ends(sys, obj, force_nota) {
        draw_arc(score, container, e, &score[obj].notes, score[obj].mark_id, true, env);
    }
}

pub(super) fn draw_slur(
    score: &StaffLayout,
    sys: SysId,
    container: &mut Node,
    slur: SlurId,
    force_nota: Option<Notation>,
    env: &Env,
) {
    if let Some(e) = score.slur_ends(sys, slur, force_nota) {
        draw_arc(score, container, e, &score[slur].notes, score[slur].mark_id, false, env);
    }
}

// -----------------------------------------------------------------------
// drawLrcExtend（render.cpp::drawLrcExtend）

pub(super) fn draw_lrc_extend(score: &StaffLayout, sys: SysId, container: &mut Node, ext: LrcExtId) {
    let begin = score.sys_begin_tick(sys);
    let end = score.sys_end_tick(sys);
    let x = &score[ext];
    if x.span.start_tick.compare_to(&end) >= 0 {
        return;
    }
    if x.span.end_tick.compare_to(&begin) < 0 {
        return;
    }
    // stop 为空＝melisma 被休止打断，终点取 endNote；否则取下一音节。
    let Some(start) = x.start else { return };
    if x.stop.is_none() && x.notes.end_note.is_none() {
        return;
    }
    let has_prev = x.span.start_tick.compare_to(&begin) < 0;
    let has_next = x.span.end_tick.compare_to(&end) >= 0;

    // 跨系统时分段：续接段从本系统内容起点画，跨出段画到本系统末尾
    let ms = &score[sys].measures;
    let m0 = ms[0];
    let m_last = ms[ms.len() - 1];
    let sys_left = score.measure_xpos(m0) + score[m0].data_pos;
    let sys_right = score.measure_xpos(m_last) + score[m_last].width;

    let st = &score[start];
    let left = if has_prev {
        sys_left
    } else {
        let c = score[x.notes.start_note.expect("续腔有起音")].chord;
        let mif_l = score[score[c].measure].measure_info;
        st.x + score.measure_xpos(mif_l) + st.x_offset + st.width
    };
    let right = if has_next {
        sys_right
    } else {
        let c = score[x.notes.end_note.expect("续腔有止音")].chord;
        let mif_r = score[score[c].measure].measure_info;
        if let Some(stop) = x.stop {
            score[stop].x + score.measure_xpos(mif_r) + score[stop].x_offset
        } else {
            // 休止打断：止于最后续腔音的右缘
            let en = x.notes.end_note.expect("续腔有止音");
            score[en].x + score.head_width(en) + score.measure_xpos(mif_r)
        }
    };
    let y = -st.y;
    add_line(container, left, y, right, y, 1.0);
}

// -----------------------------------------------------------------------
// drawTuplet（render.cpp::drawTuplet）

pub(super) fn draw_tuplet(score: &StaffLayout, container: &mut Node, obj: TupletId, env: &Env) {
    let eng = &score.options;
    let chl = score.tuplet_start_chord(obj);
    let chr = score.tuplet_end_chord(obj);
    let nota = score
        .note_part_staff(score[chl].notes[0])
        .get_notation(&score.chord_tick(chl));
    let above = score[obj].span.above;

    let mut plx = score.chord_stem_x(chl) + score.pm_xpos(score[chl].measure);
    let ply;
    let mut prx = score.chord_stem_x(chr) + score.pm_xpos(score[chr].measure);
    let pry;

    let sign = if above { 1.0 } else { -1.0 };
    let mut bracket = false;

    if nota == Notation::JianPu {
        let ntl = score[chl].notes[0];
        let ntr = score[chr].notes[0];
        // 端点对齐到简谱数字中心
        let wl = eng.jianpu_font.measure_text(env.mc, &score.note_number(ntl));
        let wr = eng.jianpu_font.measure_text(env.mc, &score.note_number(ntr));
        plx = score[ntl].x + wl / 2.0 + score.pm_xpos(score[chl].measure);
        prx = score[ntr].x + wr / 2.0 + score.pm_xpos(score[chr].measure);
        let dot = js::max(score.note_octave_jp(ntl), score.note_octave_jp(ntr));
        ply = if dot > 0.0 { -4.0 } else { 3.0 };
        pry = ply;
    } else {
        // determine bracket: use when stem direction matches above or no beams
        bracket = true;
        if let Some(b) = score[obj].bracket {
            bracket = b;
        } else if above == score[chl].stem_up {
            bracket = score[chl].beams.is_empty();
        }
        [ply, pry] = score.tuplet_staff_ends(obj);
    }

    let tg = TupletGlyph::new(
        Point::new(plx, ply),
        Point::new(prx, pry),
        score[obj].actual as f64,
        &TupletStyle {
            kind: if bracket { TupletKind::Bracket } else { TupletKind::Number },
            color: BLACK,
            music: eng.music_font.clone(),
            meta: true,
            line_width: Some(1.0),
            foot: Some(sign * 10.0),
            gap_pad: None,
            arc: None,
        },
        env,
    );
    for it in tg.items {
        container.push(it);
    }
}

// -----------------------------------------------------------------------
// drawEnding（render.cpp::drawEnding）

/// 混排里房号竖脚底离简谱层原点的空（高音点 + 简谱连音弧）。房号排在简谱层之上，
/// 系统纵向范围同步加 `MIXED_ENDING_BAND`，行距随之撑开。
const MIXED_ENDING_GAP: f64 = 16.0;

/// 一个房在本系统里的横向范围与 `yPos`（`yPos − 30` 是房号基线、竖脚底，再往上 20 是括线；None = 缺省位置 0）。
///
/// 竖向堆叠顺序同简谱：**房号线在和弦之上、跳转字在房号线之上**，有和弦行就按和弦行定。
/// 带坐标的五线谱档从前把房号线固定在谱表上方 30–50，和弦抬高后两者压在一起（018），现在与自动铺排一样按和弦行定。
pub fn ending_place(score: &StaffLayout, e: EndingId, sys: SysId, mixed: bool) -> EndingPlace {
    let obj = &score[e];
    let s = &score[sys];
    // 房跨系统：起点在前面的系统里，这一段从本系统首小节画起、不画左脚不印房号；终点在后面的系统里，画到本系统末小节、不封口
    let starts_here = score.sys_contains(sys, &obj.span.start_tick);
    let ends_here = score.sys_contains(sys, &obj.span.end_tick);
    let mif_l = if starts_here { obj.start_measure } else { s.measures[0] };
    let mif_r = if ends_here {
        obj.end_measure
    } else {
        s.measures[s.measures.len() - 1]
    };
    let left = score.measure_xpos(mif_l) + score[mif_l].data_pos - 5.0 - score[mif_l].sib_key_offset;
    let mut right = score.measure_xpos(mif_r) + score[mif_r].data_end;

    let idx = score[mif_r].index + 1;
    if idx < score.measures.len() {
        right -= score.measures[idx].sib_key_offset;
    }

    let mut y_pos: Option<f64> = None;
    if !s.staves.is_empty() {
        let st = &s.staves[0];
        if st.has_harmony {
            y_pos = Some(-(st.harmony_y + 3.0 + score.harmony_band()[0]) + 26.0);
        } else if mixed {
            y_pos = Some(st.mixed_top() + 30.0 - MIXED_ENDING_GAP);
        } else {
            y_pos = Some(js::min(20.0, st.min_y + 26.0)); // 20 = 不给 yPos 时的缺省位置；高音、上方弧再往上让
        }
    }

    EndingPlace {
        left,
        right,
        y_pos,
        starts_here,
        ends_here,
    }
}

/// 房的括线与房号：画法与简谱引擎共用 `nota_scene::ending::add_ending_bracket`（房号从横线往下按墨迹定位）。
/// 跨系统的房按系统裁段，续段不画左脚、不印房号。
pub(super) fn draw_ending(score: &StaffLayout, container: &mut Node, obj: EndingId, sys: SysId, mixed: bool, env: &Env) {
    let EndingPlace {
        left,
        right,
        y_pos,
        starts_here,
        ends_here,
    } = ending_place(score, obj, sys, mixed);
    let eng = &score.options;
    let y0 = -30.0;
    let vlen = 20.0;
    let hlen = 10.0;

    let mut grp = translated(0.0, y_pos.map_or(0.0, |y| y - vlen));
    add_ending_bracket(
        &mut grp,
        &EndingBracket {
            x0: left,
            x1: right,
            top: y0,
            drop: vlen,
            left_foot: starts_here,
            right_foot: ends_here && score[obj].has_stop,
            line_width: 1.0,
            color: BLACK,
            label: starts_here.then(|| EndingLabel {
                text: score[obj].number.clone(),
                font: Font::new(eng.word_font.as_str(), 20.0),
                dx: hlen,
            }),
            classes: None,
        },
        env,
    );
    container.push(grp);
}
