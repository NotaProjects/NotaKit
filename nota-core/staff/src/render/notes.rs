use super::*;

pub fn draw_notes_normal(score: &StaffLayout, container: &mut Node, md: PmId, sub_staff: usize, env: &Env) {
    let eng = &score.options;
    let fs = eng.music_font.size;
    let meta = score.meta;
    let pm = &score[md];
    // ---- noteheads, rests, stems, flags ----
    if !eng.hides("clef") {
        for (&offset, mark) in &pm.clefs {
            if offset == Fraction::default() {
                continue;
            }
            let x = score.measure_get_ent_pos(pm.measure_info, &offset);
            let mut g = Node::group();
            g.add_class(&format!("nk-clef-mark-{}", mark.id.0));
            if let Some(id) = mark.event {
                g.add_class(&format!("nk-inline-{}", id.0));
            }
            draw_clef(&mark.signature, &mut g, x - 26., fs, 0.72, env);
            container.push(g);
        }
    }
    for &c in &pm.chords {
        if let Some(g) = draw_chord_normal(score, md, c, sub_staff, env) {
            container.push(g);
        }
    }

    // ---- notations (fermata 等) ----
    for &c in &pm.chords {
        let ch = &score[c];
        if (ch.notations.is_empty() && !ch.breath) || ch.notes.is_empty() {
            continue;
        }
        if score.note_staff(ch.notes[0]) != sub_staff {
            continue;
        }
        let stem_x = score.chord_stem_x(c);
        let short = ch.stem_up && ch.note_type().compare_to(&f4()) < 0;
        // 换气：SMuFL 逗号，符头右边一格、谱表第一线之上半格
        if ch.breath {
            let left = if short {
                stem_x - ch.notehead_width(meta)
            } else {
                stem_x
            };
            add_smufl(
                container,
                &breath_comma(),
                left + ch.notehead_width(meta) + 8.0,
                -5.0,
                fs,
                env,
            );
        }
        // 同一组墨迹已经在排版时让开符干及相邻奏法。
        for nota in &ch.notations {
            let mut group = Node::group();
            group.id = Some(Identity {
                id: Some(nota.mark_id.0),
                ..ident(IdentityKind::Annotation)
            });
            let data = group.data.get_or_insert_with(Default::default);
            data.insert("markId".into(), nota.mark_id.0.into());
            data.insert("eventId".into(), ch.id.into());
            if nota.wedge() {
                draw_staccatissimo(&mut group, nota.x, nota.y, nota.above);
            } else {
                add_smufl(&mut group, &nota.symbol, nota.x, nota.y, fs, env);
            }
            container.push(group);
        }
    }

    // ---- 双音震音：起头和弦与同声部下一个收尾和弦之间的杠 ----
    for (i, &a) in pm.chords.iter().enumerate() {
        let ca = &score[a];
        let Some(strokes) = tremolo_pair_of(ca, true) else {
            continue;
        };
        let voice = ca.voice();
        let next = pm.chords[i + 1..]
            .iter()
            .copied()
            .find(|&b| score[b].voice() == voice && !score[b].grace());
        if let Some(b) = next.filter(|&b| tremolo_pair_of(&score[b], false).is_some()) {
            draw_tremolo_pair(score, container, a, b, strokes, md, sub_staff);
        }
    }

    // ---- arpeggio：竖向波浪线，整 part 画一次 ----
    if sub_staff == 0 {
        for &a in &pm.arpegs {
            let arp = &score[a];
            if arp.notes.is_empty() {
                continue;
            }
            let n0 = arp.notes[0];
            let n1 = arp.notes[arp.notes.len() - 1];
            let y0 = score.pm_staff_y(md, score.note_staff(n0)) + score.note_cy(n0) + 8.0;
            let y1 = score.pm_staff_y(md, score.note_staff(n1)) + score.note_cy(n1) - 8.0;
            let left = score.arpeggiate_ink_left(a, &pm.note_entries);
            let x = (if left.is_finite() {
                left
            } else {
                score.measure_get_ent_pos(pm.measure_info, &score[score[n0].chord].offset)
            }) - ARPEGGIO_LEAD;
            container.push(arpeggio_group(x, y1, y0, fs, BLACK, env));
        }
    }

    // ---- ledger lines, dots, accidentals from NoteEntries ----
    for &e in &pm.note_entries {
        let ent = &score[e];
        if ent.sub_staff != sub_staff {
            continue;
        }
        for &(ledger_line, [lx1, lx2]) in &ent.leger.ranges {
            let ly = -ledger_line * 5.0;
            add_line(container, lx1 - 3.0, ly, lx2 + 3.0, ly, eng.line_widths.leger);
        }
        // 附点无条件照 ent.dot.dots 画。别加「本小节得有非休止的附点音符」这层外条件：
        // 只有附点休止的小节（《那一天正来临》）附点会整条吞掉
        for &dot_line in &ent.dot.dots {
            add_smufl(
                container,
                &gs("augmentationDot"),
                ent.dot.dot_pos,
                -5.0 * dot_line,
                fs,
                env,
            );
        }
        for it in &ent.acc.accidentals {
            let Some(xpos) = it.xpos else { continue };
            let mut ax = xpos - 1.0;
            let ay = -it.line * 5.0;
            let sc = it.scale;
            for sym in &it.symbols {
                if sc != 1.0 {
                    add_smufl_scaled(container, sym, ax, ay, fs, sc, sc, env);
                } else {
                    add_smufl(container, sym, ax, ay, fs, env);
                }
                ax += smufl_width(meta, sym) * sc;
            }
        }
    }
}
