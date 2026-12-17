use super::*;

/// layoutAttr 之后：把每小节音符横向铺到 [dataPos, dataEnd] 内（按节奏槽比例）。
pub(super) fn auto_place_notes(score: &mut StaffLayout) {
    for i in 0..score.measures.len() {
        let slots = auto_measure_slots(score, i);
        if slots.is_empty() {
            continue;
        }
        let mif = MeasId(i);
        // 过满被压的小节：各槽按 `squeezedSlot` 压过的宽，按累计位置比例铺
        let sq = score.pass_cache.squeeze.get(&i).copied();
        let mut pos: Vec<f64> = Vec::with_capacity(slots.len());
        let mut acc = slots[0].nat - slots[0].fixed;
        for sl in &slots {
            pos.push(if sq.is_none() { sl.nat } else { acc + sl.fixed });
            acc += match sq {
                None => sl.slot,
                Some(sq) => squeezed_slot(sl, sq),
            };
        }
        let last = slots[slots.len() - 1];
        let nat_total = if sq.is_none() { last.nat + last.slot } else { acc + last.fixed };
        let m = &score[mif];
        let has_attr = m.clef_pos.is_some() || m.key_pos.is_some() || m.time_pos.is_some();
        let pad = match sq {
            None => AUTO_NOTE_PAD,
            Some(sq) => (AUTO_NOTE_PAD * squeezed_pad(sq)) / MEASURE_PAD,
        };
        let left = m.data_pos
            + pad
            + if has_attr {
                match sq {
                    None => AUTO_ATTR_GAP,
                    Some(sq) => squeezed_attr_gap(sq),
                }
            } else {
                0.0
            };
        let right = m.data_end - pad;
        let inner = js::max(right - left, AUTO_MIN_SLOT);
        let mut x_of: HashMap<Fraction, f64> = HashMap::new();
        for (k, s) in slots.iter().enumerate() {
            let stretch = (inner - last.fixed).max(0.) / (nat_total - last.fixed).max(0.001);
            let x = left + s.fixed + (pos[k] - s.fixed) * stretch;
            x_of.insert(s.offset, x);
            score[mif].ent_pos.set(s.offset, x);
        }
        for p in part_ids(score) {
            let Some(md) = pm_at(score, p, i) else { continue };
            let chords = score[md].chords.clone();
            for c in chords {
                if score[c].grace() {
                    continue;
                }
                let Some(&x) = x_of.get(&score[c].offset) else { continue };
                for k in 0..score[c].notes.len() {
                    let n = score[c].notes[k];
                    score[n].x = x;
                }
                // 和弦里的二度：翻到另一侧的那个头错开一个头宽（从前只有 Sibelius 原文做）
                score.chord_apply_flip_offset(c);
                // 倚音挨着主音排：前倚音在左、由近到远一个一个往左数，后倚音在右
                let before = graces_of(score, md, c, false);
                let nb = before.len() as f64;
                for (k, &g) in before.iter().enumerate() {
                    for q in 0..score[g].notes.len() {
                        let n = score[g].notes[q];
                        score[n].x = x - AUTO_GRACE_GAP - (nb - k as f64) * AUTO_GRACE_STEP;
                    }
                }
                for (k, g) in graces_of(score, md, c, true).into_iter().enumerate() {
                    for q in 0..score[g].notes.len() {
                        let n = score[g].notes[q];
                        score[n].x = x + AUTO_GRACE_GAP + (k as f64 + 1.0) * AUTO_GRACE_STEP;
                    }
                }
            }
            // NoteEntry（加线/附点/临时记号）按最终位置重排
            for k in 0..score[md].note_entries.len() {
                let e = score[md].note_entries[k];
                score.entry_layout(e, true, ACC_DOWNSTEM_CLEAR);
            }
            // 符杠斜率/端点依赖音符 x → 重排
            for k in 0..score[md].beams.len() {
                let g = score[md].beams[k];
                score.beam_refresh(g);
            }
            // 杠中间的休止让开杠（要在符干长定了之后）
            for k in 0..score[md].beams.len() {
                let g = score[md].beams[k];
                score.beam_clear_rests(g);
            }
            // 歌词：按音符最终位置补正 x
            for k in 0..score[md].lyrics.len() {
                let l = score[md].lyrics[k];
                if let Some(&x) = x_of.get(&score[l].offset) {
                    score[l].x = x;
                }
            }
        }
    }
    // 跨小节延音线两端的位置确定后，贴近符头的奏法才能让开它。
    for i in 0..score.part_measures.len() {
        score.pm_layout_notations(PmId(i));
    }
}
