use super::*;

/// 某小节内所有声部音符的节奏槽：offset(measure-relative) → 自然累计 x + 该 offset 的槽宽。
pub(super) fn auto_measure_slots(score: &mut StaffLayout, mi: usize) -> Vec<Slot> {
    if let Some(Some(hit)) = score.pass_cache.slots.get(mi) {
        return hit.clone();
    }
    let mc = score.mc;
    // 同 offset 多声部/和弦取最短时值
    let mut dur_at = std::collections::BTreeMap::<Fraction, f64>::new();
    let mut centers = HashMap::<Fraction, f64>::new();
    let mut grace_lead: HashMap<Fraction, f64> = HashMap::new();
    let mut fixed = HashMap::new();
    let mut inline_clefs = BTreeSet::new();
    let mut grace_tail: HashMap<Fraction, f64> = HashMap::new();
    let mut text_at: HashMap<Fraction, f64> = HashMap::new();
    let mut lyric_pairs: Vec<LyricPair> = Vec::new();
    let mut lyric_tail: HashMap<Fraction, f64> = HashMap::new();
    let mut harm_at: HashMap<Fraction, f64> = HashMap::new();
    let mut harms: Vec<(Fraction, f64)> = Vec::new();
    let harm_font = Font::new(score.options.word_font.clone(), score.options.harmony_size / score.scaling);
    for p in part_ids(score) {
        let Some(md) = pm_at(score, p, mi) else { continue };
        if !score.options.hides("clef") {
            inline_clefs.extend(score[md].clefs.keys().copied().filter(|&t| t > Fraction::default()));
        }
        for &c in &score[md].chords {
            let ch = &score[c];
            if ch.grace() {
                continue;
            }
            let key = ch.offset;
            let beat = ch.dur().to_float() / (1 + ch.beat_slots.len()) as f64;
            let center = (score.mixed && ch.visible() && !ch.placeholder)
                .then(|| ch.notehead_width(score.meta) / 2.);
            for &t in std::iter::once(&key).chain(&ch.beat_slots) {
                if let Some(dx) = center {
                    centers.entry(t).and_modify(|x| *x = x.min(dx)).or_insert(dx);
                }
                dur_at.entry(t).and_modify(|d| *d = d.min(beat)).or_insert(beat);
            }
            let gap = score.options.spaces.get(&ch.id).copied().unwrap_or_default() / score.scaling;
            if gap > 0. {
                map_max(&mut fixed, &key, gap);
            }
            // 倚音要的地方：前倚音占这个音前面那一截，后倚音占它后面那一截
            let nb = graces_of(score, md, c, false).len() as f64;
            let na = graces_of(score, md, c, true).len() as f64;
            let lead = if nb != 0.0 { nb * AUTO_GRACE_STEP + AUTO_GRACE_GAP } else { 0.0 };
            let tail = if na != 0.0 { na * AUTO_GRACE_STEP + AUTO_GRACE_GAP } else { 0.0 };
            if lead != 0.0 {
                map_max(&mut grace_lead, &key, lead);
            }
            if tail != 0.0 {
                map_max(&mut grace_tail, &key, tail);
            }
        }
        for &l in &score[md].lyrics {
            if !score[l].empty() {
                map_max(&mut text_at, &score[l].offset, score[l].width + AUTO_LYRIC_SPACE);
            }
        }
        // 西文词与词之间留一个空格（latinWordBreak）；同一段里本小节相邻的两个音节
        let mut by_verse: Vec<(String, Vec<LyricId>)> = Vec::new();
        for &l in &score[md].lyrics {
            if score[l].empty() {
                continue;
            }
            let num = score[l].num();
            match by_verse.iter_mut().find(|(k, _)| *k == num) {
                Some((_, v)) => v.push(l),
                None => by_verse.push((num, vec![l])),
            }
        }
        for (_, list) in by_verse.iter_mut() {
            js::sort_by(list, |a, b| score[*a].offset.compare_to(&score[*b].offset) as f64);
            for k in 0..list.len().saturating_sub(1) {
                let l = &score[list[k]];
                let n = &score[list[k + 1]];
                if l.offset.compare_to(&n.offset) == 0 {
                    continue;
                }
                let gap = if l.end() && latin_word_break(&l.text(), &n.text()) {
                    AUTO_LYRIC_SPACE + l.font.measure_text(mc, " ")
                } else {
                    AUTO_LYRIC_SPACE
                };
                if gap > AUTO_LYRIC_SPACE {
                    map_max(&mut text_at, &l.offset, (l.width + n.width) / 2.0 + gap);
                }
                lyric_pairs.push(LyricPair {
                    a: l.offset,
                    b: n.offset,
                    need: (l.width + n.width) / 2.0 + gap,
                    hard: (l.width + n.width) / 2.0 + gap - AUTO_LYRIC_SPACE + HARD_LYRIC_SPACE,
                    tight: (l.width + n.width) / 2.0 + gap - AUTO_LYRIC_SPACE,
                });
            }
            // 本小节最后一个字：右半个字加字距要在小节里放下
            if let Some(&last) = list.last() {
                let lk = score[last].offset;
                map_max(&mut lyric_tail, &lk, score[last].width / 2.0);
            }
        }
        for &h in &score[md].harmonies {
            harms.push((score[h].offset, harm_font.measure_text(mc, &score[h].as_plain_text(None))));
        }
    }
    // 小谱号独立占列。落在长音或空小节内时拆分相邻列的排版权重，保留精确拍位。
    for tick in inline_clefs {
        *fixed.entry(tick).or_default() += 28.;
        if !dur_at.contains_key(&tick) {
            let next = dur_at.range(tick..).next().map_or(score.measures[mi].dur, |(&t, _)| t);
            if let Some((prev, d)) = dur_at.range_mut(..tick).next_back() {
                *d = tick.distance_from(*prev);
            } else {
                dur_at.insert(Fraction::default(), tick.to_float());
            }
            dur_at.insert(tick, next.distance_from(tick));
        }
    }
    // 和弦符号：相邻两个的中心距至少各自半宽之和
    let (onsets, durations): (Vec<_>, Vec<_>) = dur_at.into_iter().unzip();
    let meas_end = score.measures[mi].dur;
    harms.sort_by_key(|h| h.0);
    let min_harm =
        |text_at: &mut HashMap<Fraction, f64>, harm_at: &mut HashMap<Fraction, f64>, key: &Fraction, w: f64| {
            map_max(text_at, key, w);
            map_max(harm_at, key, w);
        };
    for k in 1..harms.len() {
        let (a, b) = (harms[k - 1], harms[k]);
        let need = (a.1 + b.1) / 2.0 + AUTO_HARMONY_SPACE;
        if onsets.is_empty() {
            break;
        }
        let ia = onsets.partition_point(|&t| t <= a.0).saturating_sub(1);
        let c0 = onsets[ia];
        let c1 = onsets.get(ia + 1).copied().unwrap_or(meas_end);
        if b.0 <= c1 {
            let f = b.0.distance_from(a.0) / or_one(c1.distance_from(c0));
            if f > 0.0 {
                min_harm(&mut text_at, &mut harm_at, &onsets[ia], need / f);
            }
        }
    }
    for h in &harms {
        if onsets.binary_search(&h.0).is_ok() {
            min_harm(&mut text_at, &mut harm_at, &h.0, h.1 + AUTO_HARMONY_SPACE);
        }
    }
    let mut slots: Vec<Slot> = Vec::new();
    // 各谱表（声部:谱表）逐拍位的墨迹
    let mut ink_by_staff: Vec<(String, Vec<InkAt>)> = Vec::new();
    score.measures[mi].mixed_centers = centers;
    let reach = entry_reach(score, mi, &mut ink_by_staff);
    let lead_at = |key: &Fraction| -> f64 {
        let l = -reach.get(key).map_or(0.0, |r| r.left);
        if l > 0.0 {
            l + AUTO_ACC_CLEAR
        } else {
            0.0
        }
    };
    let gl = |key: &Fraction| grace_lead.get(key).copied().unwrap_or(0.0);
    // 首音带前倚音：整串往右让出那截；首音的临时记号也让出来
    let mut nat = if onsets.is_empty() { 0.0 } else { gl(&onsets[0]) + lead_at(&onsets[0]) };
    // 后倚音与下一个音的前倚音要的那截
    let graces_after = |k: usize| -> f64 {
        let tail = grace_tail.get(&onsets[k]).copied().unwrap_or(0.0);
        tail + onsets.get(k + 1).map_or(0.0, |next| gl(next))
    };
    // 这个槽至少要多宽：本拍位的墨迹右缘 + 下一个音的临时记号那截
    let ink_need = |k: usize| -> f64 {
        let Some(next) = onsets.get(k + 1) else { return 0.0 };
        let lead = lead_at(next);
        if lead != 0.0 {
            reach.get(&onsets[k]).map_or(0.0, |r| r.right) + lead
        } else {
            0.0
        }
    };
    let spans = tuplet_spans(score, mi);
    let mut k = 0usize;
    while k < onsets.len() {
        let key = &onsets[k];
        if let Some(span) = spans.iter().find(|sp| sp.s.compare_to(key) == 0).copied() {
            // 连音组：段内 x 随时间线性走——组内等分，与外部拍位只在组首组尾对齐
            let mut j = k;
            while j + 1 < onsets.len() && onsets[j + 1].compare_to(&span.e) < 0 {
                j += 1;
            }
            let sub_end = (j + 2).min(onsets.len());
            let sub = &onsets[k..sub_end];
            let ga: Vec<f64> = (0..sub.len()).map(|i| graces_after(k + i)).collect();
            let w = tuplet_span_width(score, mi, span, sub, &ga, &harm_at);
            let s = span.s;
            let len = span.e.distance_from(s);
            let x0 = nat;
            for i in k..=j {
                let at = x0 + (w * onsets[i].distance_from(s)) / len;
                if i > k {
                    let last = slots.last_mut().expect("前面放过槽");
                    let v = at - last.nat;
                    last.slot = v;
                    last.min = v;
                    last.hard = v;
                    last.tight = v;
                }
                slots.push(Slot {
                    fixed: 0.,
                    offset: onsets[i],
                    nat: at,
                    slot: 0.0,
                    min: 0.0,
                    hard: 0.0,
                    tight: 0.0,
                });
            }
            // 组尾之后
            let tail = js::max(auto_slot_width(durations[j]), text_at.get(&onsets[j]).copied().unwrap_or(0.0))
                + graces_after(j);
            let last = slots.last_mut().expect("刚放过槽");
            nat = js::max(x0 + w, last.nat + tail);
            let v = nat - last.nat;
            last.slot = v;
            last.min = v;
            last.hard = v;
            last.tight = v;
            k = j + 1;
            continue;
        }
        let text = text_at.get(key).copied().unwrap_or(0.0);
        let ink = ink_need(k);
        let slot = js::max(js::max(auto_slot_width(durations[k]), text), ink) + graces_after(k);
        let harm = harm_at.get(key).copied().unwrap_or(0.0);
        let tail = lyric_tail.get(key).copied();
        let min = js::min(
            slot,
            js::max(js::max(SQUEEZE_MIN_SLOT, harm), tail.map_or(0.0, |t| t + AUTO_LYRIC_SPACE)) + graces_after(k),
        );
        let hard = js::min(
            min,
            js::max(js::max(HARD_MIN_SLOT, harm), tail.map_or(0.0, |t| t + HARD_LYRIC_SPACE)) + graces_after(k),
        );
        let tight = js::min(hard, js::max(js::max(TIGHT_MIN_SLOT, harm), tail.unwrap_or(0.0)) + graces_after(k));
        slots.push(Slot { fixed: 0., offset: *key, nat, slot, min, hard, tight });
        nat += slot;
        k += 1;
    }
    // 墨迹按各谱表相邻两个音算，摊到两音之间的各槽上
    for (_, list) in ink_by_staff.iter_mut() {
        js::sort_by(list, |a, b| a.offset.compare_to(&b.offset) as f64);
        for n in 0..list.len() {
            let a = list[n];
            let b = list.get(n + 1).copied();
            let ia = find_slot(&slots, &a.offset);
            let ib = match b {
                Some(b) => find_slot(&slots, &b.offset),
                None => slots.len() as isize,
            };
            if ia < 0 || ib <= ia {
                continue;
            }
            let lead = match b {
                Some(b) if b.left < 0.0 => -b.left + 1.0,
                _ => 0.0,
            };
            let has_lead = lead != 0.0 && !lead.is_nan();
            spread_over(
                &mut slots,
                ia as usize,
                ib as usize,
                a.ink + if has_lead { lead + ACC_STEM_CLEAR } else { INK_CLEAR },
                a.ink + if has_lead { lead + ACC_STEM_CLEAR } else { INK_CLEAR },
                a.ink + if has_lead { lead + TIGHT_ACC_CLEAR } else { TIGHT_INK_CLEAR },
            );
        }
    }
    // 歌词的中心距折到两字之间的各槽上：同段相邻两字的中心距（半宽和 + 字距）约束两字之间那几个槽**合起来**的宽，
    // 差额按各槽自然宽的比例摊开。全补在前一个字的槽上时，一个八分音符的字跨两个十六分音符槽，伴奏就一宽一窄；
    // 从前单字宽撑在字自己的槽上，后面钢琴插进来的十六分音符槽又各占一格，一个字实际占了一个半字宽——
    // 破碎 m30–33 / m34–37 两行最小宽 1360 / 1524 对版心 1046，只能整体等比压，字、休止、临时记号、符头压成一团。
    // 这条与上面的墨迹只改压缩用的 `min` / `hard` / `tight`，自然宽（`slot`，折行与铺得下的行）照旧。
    for pr in &lyric_pairs {
        let ia = find_slot(&slots, &pr.a);
        let ib = find_slot(&slots, &pr.b);
        if ia < 0 || ib <= ia {
            continue;
        }
        spread_over(&mut slots, ia as usize, ib as usize, pr.need, pr.hard, pr.tight);
    }
    // 纸面留空与小谱号占固定宽度，同拍的多个声部只占一次。
    let mut sum = 0.;
    for slot in &mut slots {
        sum += fixed.get(&slot.offset).copied().unwrap_or_default();
        slot.fixed = sum;
        slot.nat += sum;
    }
    let cache = &mut score.pass_cache.slots;
    if cache.len() <= mi {
        cache.resize(mi + 1, None);
    }
    cache[mi] = Some(slots.clone());
    slots
}
