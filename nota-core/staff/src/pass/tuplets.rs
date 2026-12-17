use super::*;

/// 连音段里一行的一格：拍位、要的宽、终点
type RowCell = (Fraction, f64, Fraction);

pub(super) fn find_slot(slots: &[Slot], t: &Fraction) -> isize {
    slots.binary_search_by_key(t, |sl| sl.offset).map_or(-1, |p| p as isize)
}

/// 差额按各槽自然宽的比例摊到 [ia, ib) 的每个槽上（`spreadOver`）
pub(super) fn spread_over(slots: &mut [Slot], ia: usize, ib: usize, need_min: f64, need_hard: f64, need_tight: f64) {
    let span = &mut slots[ia..ib];
    if span.is_empty() {
        return;
    }
    let nat_sum = or_one(span.iter().fold(0.0, |x, sl| x + sl.slot));
    fn raise(
        span: &mut [Slot],
        nat_sum: f64,
        want: f64,
        get: fn(&Slot) -> f64,
        set: fn(&mut Slot, f64),
        cap: fn(&Slot) -> f64,
    ) {
        let have = span.iter().fold(0.0, |x, sl| x + get(sl));
        if have >= want {
            return;
        }
        for sl in span.iter_mut() {
            let v = js::min(cap(sl), get(sl) + ((want - have) * sl.slot) / nat_sum);
            set(sl, v);
        }
    }
    raise(span, nat_sum, need_min, |s| s.min, |s, v| s.min = v, |s| s.slot);
    raise(span, nat_sum, need_hard, |s| s.hard, |s, v| s.hard = v, |s| s.min);
    raise(span, nat_sum, need_tight, |s| s.tight, |s, v| s.tight = v, |s| s.hard);
}

/// 本小节里的连音组跨度 [组首, 组尾音的终点)，各声部重叠的并成一段；跨小节、零长的不算。
/// 段内 x 随时间线性走、只在组首组尾与外部拍位对齐：逐拍位累加时，三连音八分与另一声部的普通八分合成四个槽、各被歌词撑开，三个音一疏一密。
pub(super) fn tuplet_spans(score: &StaffLayout, mi: usize) -> Vec<Span> {
    let mut raw: Vec<Span> = Vec::new();
    for p in part_ids(score) {
        let Some(md) = pm_at(score, p, mi) else { continue };
        for &t in &score[p].tuplets {
            if score[t].notes.start_note.is_none() || score[t].notes.end_note.is_none() {
                continue;
            }
            let a = score.tuplet_start_chord(t);
            let b = score.tuplet_end_chord(t);
            if score[a].measure != md || score[b].measure != md || score[a].grace() || score[b].grace() {
                continue;
            }
            let e = score[b].end_offset;
            if e.compare_to(&score[a].offset) > 0 {
                raw.push(Span { s: score[a].offset, e });
            }
        }
    }
    js::sort_by(&mut raw, |x, y| x.s.compare_to(&y.s) as f64);
    let mut out: Vec<Span> = Vec::new();
    for r in raw {
        match out.last_mut() {
            Some(prev) if r.s.compare_to(&prev.e) < 0 => {
                if r.e.compare_to(&prev.e) > 0 {
                    prev.e = r.e;
                }
            }
            _ => out.push(r),
        }
    }
    out
}

/// 连音段要多宽：段内 x 随时间线性走（`tupletSpanWidth`）。`ga[i]` = `gracesAfter(i)`
pub(super) fn tuplet_span_width(
    score: &StaffLayout,
    mi: usize,
    span: Span,
    onsets: &[Fraction],
    ga: &[f64],
    harm_at: &HashMap<Fraction, f64>,
) -> f64 {
    let s = span.s;
    let e = span.e;
    let len = e.distance_from(s);
    let in_span = |t: Fraction| t >= s && t < e;
    let mut w = 0.0;
    let mut need = |a: Fraction, b: Fraction, width: f64| {
        if b > a {
            w = js::max(w, (width * len) / b.distance_from(a));
        }
    };
    // 拍位 → 这一拍要的宽与它的终点（行按插入序）
    let mut rows: Vec<(String, Vec<RowCell>)> = Vec::new();
    let mut put = |key: String, t: Fraction, width: f64, end: Fraction| {
        if !in_span(t) {
            return;
        }
        let ri = match rows.iter().position(|(k, _)| *k == key) {
            Some(i) => i,
            None => {
                rows.push((key, Vec::new()));
                rows.len() - 1
            }
        };
        let m = &mut rows[ri].1;
        match m.iter_mut().find(|x| x.0 == t) {
            Some(cur) => {
                cur.1 = js::max(cur.1, width);
                cur.2 = cur.2.max(end);
            }
            None => m.push((t, js::max(0.0, width), end)),
        }
    };
    let pids = part_ids(score);
    for (pi, &p) in pids.iter().enumerate() {
        let Some(md) = pm_at(score, p, mi) else { continue };
        let end_of = |c: ChordId| score[c].end_offset;
        for &c in &score[md].chords {
            let ch = &score[c];
            if !ch.grace() {
                put(
                    format!("n{pi}/{}", js::num_to_string(ch.voice())),
                    ch.offset,
                    auto_slot_width(ch.dur().to_float()),
                    end_of(c),
                );
            }
        }
        for &l in &score[md].lyrics {
            let ly = &score[l];
            if !ly.empty() {
                put(format!("l{pi}/{}", ly.num()), ly.offset, ly.width + AUTO_LYRIC_SPACE, end_of(ly.chord));
            }
        }
    }
    // 行内下一件也在本小节的就到它为止，最后一件到它那个音的终点
    let mut after: HashMap<String, Fraction> = HashMap::new();
    let mut near = |key: String, t: Fraction| {
        if t >= e {
            let v = after.get(&key).copied().unwrap_or(t).min(t);
            after.insert(key, v);
        }
    };
    for (pi, &p) in pids.iter().enumerate() {
        let Some(md) = pm_at(score, p, mi) else { continue };
        for &c in &score[md].chords {
            let ch = &score[c];
            if !ch.grace() {
                near(format!("n{pi}/{}", js::num_to_string(ch.voice())), ch.offset);
            }
        }
        for &l in &score[md].lyrics {
            let ly = &score[l];
            if !ly.empty() {
                near(format!("l{pi}/{}", ly.num()), ly.offset);
            }
        }
    }
    for (key, m) in &rows {
        let mut ts: Vec<Fraction> = m.iter().map(|x| x.0).collect();
        ts.sort_unstable();
        for (i, &t) in ts.iter().enumerate() {
            let cur = m.iter().find(|x| x.0 == t).expect("同一张表");
            let b = ts.get(i + 1).copied().or_else(|| after.get(key).copied()).unwrap_or(cur.2);
            need(t, b, cur.1);
        }
    }
    // 全体相邻拍位：不同声部的音不叠在一起，和弦符号、倚音的地方照留
    let ts = onsets;
    for (i, &t) in ts.iter().enumerate() {
        if in_span(t) {
            let b = ts.get(i + 1).copied().unwrap_or(e).min(e);
            need(t, b, js::max(AUTO_CROSS_VOICE_GAP, harm_at.get(&onsets[i]).copied().unwrap_or(0.0)) + ga[i]);
        }
    }
    w
}
