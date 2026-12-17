use super::*;

/// 本小节各拍位上音符墨迹的横向范围，相对符头列的 x（各谱表各声部取并）。
/// 量法：把这一拍位的和弦先放在 x = 0，照 `autoPlaceNotes` 同一套（`applyFlipOffset` + `NoteEntry.layout`）排一遍临时记号。
///
/// - `left`：临时记号与左翻符头往左伸出的那截；带琶音再让出 `ARPEGGIO_RESERVE`（琶音画在符头与临时记号左边，
///   首音的琶音也就不压小节线）。
/// - `ink`：墨迹右缘＝符头、附点、不在杠里的朝上符尾、休止字形，只给压缩用的最小宽。
/// - `by_staff`：同样的量**逐谱表**（声部:谱表）记一份，压缩的最小宽取同一谱表相邻两个音
///   （本音墨迹右缘 + 下一个音往左伸出那截），差额按自然宽的比例摊到两音之间的各槽上；小节末一个音也算
///   （不然压紧时符尾贴到小节线上）。从前按拍位跨谱表合起来压在本拍位的槽上：左手附点四分的附点、
///   单独八分音符的符尾把右手同一拍的十六分音符槽撑宽，伴奏忽宽忽窄（破碎 m84）。
pub(super) fn entry_reach(
    score: &mut StaffLayout,
    mi: usize,
    by_staff: &mut Vec<(String, Vec<InkAt>)>,
) -> HashMap<Fraction, Reach> {
    let meta = score.meta;
    let mut out: HashMap<Fraction, Reach> = HashMap::new();
    for p in part_ids(score) {
        let Some(md) = pm_at(score, p, mi) else { continue };
        let ents = score[md].note_entries.clone();
        for e in ents {
            let mut chords: Vec<ChordId> = Vec::new();
            for &n in &score[e].notes {
                let c = score[n].chord;
                if !chords.contains(&c) {
                    chords.push(c);
                }
            }
            for c in chords {
                for i in 0..score[c].notes.len() {
                    let n = score[c].notes[i];
                    score[n].x = 0.0;
                }
                score.chord_apply_flip_offset(c);
            }
            score.entry_layout(e, true, ACC_DOWNSTEM_CLEAR);
            let mut left = 0.0;
            let mut right = 0.0;
            // 连符尾在内的墨迹右缘（不在杠里、符干朝上的符尾往右伸）：只给压缩的最小宽用
            let mut ink = 0.0;
            for &n in &score[e].notes {
                let c = score[n].chord;
                let ch = &score[c];
                right = js::max(right, score[n].x + score.head_width(n));
                if score.mixed && ch.visible() {
                    let [l, r] = crate::jprow::reach(score, n);
                    left = js::min(left, l);
                    right = js::max(right, r);
                }
                if !ch.rest() {
                    left = js::min(left, score[n].x);
                }
                if ch.dot() > 0.0 {
                    right = js::max(right, score[e].dot.dot_pos + ch.dot() * AUTO_DOT_STEP);
                }
                let flag = if !ch.beams.is_empty() || !ch.stem_up { String::new() } else { ch.tail_sym(true) };
                if !flag.is_empty() {
                    ink = js::max(ink, score.chord_stem_x(c) + smufl_width(meta, &flag));
                }
            }
            for a in &score[e].acc.accidentals {
                if let Some(x) = a.xpos {
                    left = js::min(left, x);
                }
            }
            // 琶音线画在符头、临时记号左边，要让出它的宽
            if score[e].notes.iter().any(|&n| score[n].arpeg.is_some()) {
                left -= ARPEGGIO_RESERVE;
            }
            let offset = score[e].offset;
            let key = offset;
            let cur = out.get(&key).copied();
            out.insert(
                key,
                Reach {
                    left: js::min(cur.map_or(0.0, |c| c.left), left),
                    right: js::max(cur.map_or(0.0, |c| c.right), right),
                    ink: js::max(js::max(cur.map_or(0.0, |c| c.ink), ink), right),
                },
            );
            let sk = format!("{}:{}", score[p].pid, score[e].sub_staff);
            let pos = match by_staff.iter().position(|(k, _)| *k == sk) {
                Some(i) => i,
                None => {
                    by_staff.push((sk, Vec::new()));
                    by_staff.len() - 1
                }
            };
            let list = &mut by_staff[pos].1;
            if let Some(same) = list.iter_mut().find(|x| x.offset.compare_to(&offset) == 0) {
                same.left = js::min(same.left, left);
                same.ink = js::max(js::max(same.ink, ink), right);
            } else {
                list.push(InkAt { offset, left, ink: js::max(ink, right) });
            }
        }
    }
    out
}

pub(super) fn map_max(m: &mut HashMap<Fraction, f64>, key: &Fraction, w: f64) {
    let v = js::max(m.get(key).copied().unwrap_or(0.0), w);
    m.insert(key.to_owned(), v);
}
