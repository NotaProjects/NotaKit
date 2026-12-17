//! 每个声部、每段歌词单独排序。续腔以显式结束事件定位。
use super::*;
use nota_scene::text::CompressMode;

pub(super) fn attach<'d>(sl: &mut StaffLayout<'d>, music: &'d ns::Music, loc: &Locations) {
    let mut lanes = BTreeMap::new();
    // 交叉延长线可以按不同顺序闭合，绘制顺序只取决于段号与谱面上的音组。
    let mut lyrics = music.marks.iter().filter_map(|mark| {
        let ns::MarkKind::Lyric {
            start,
            end,
            verse,
            text,
            position,
        } = &mark.kind
        else {
            return None;
        };
        Some((*verse, *loc.chords.get(start)?, text, position, end))
    }).collect::<Vec<_>>();
    lyrics.sort_by_key(|(verse, chord, ..)| (*verse, chord.0));
    for (verse, a, text, position, end) in lyrics {
        let md = sl[a].measure;
        let p = sl[md].part;
        let mut item = LyricLayout::new(md, verse, text, position.as_deref(), a);
        item.offset = sl[a].offset;
        item.font = sl.defaults.lyric_font.clone();
        item.compress = CompressMode::parse(&sl.options.punct_compress);
        let l = sl.pm_new_lyric(md, item);
        sl.lyric_update_width(l);
        let key = (p.0, sl[a].voice_index);
        let verses = lanes.entry(key).or_insert_with(BTreeMap::new);
        verses.entry(verse).or_insert_with(Vec::new).push(l);
        if let Some(&b) = end.as_ref().and_then(|id| loc.chords.get(id)) {
            let ext = sl.part_new_lrc_extend(p);
            sl[ext].span.start_tick = sl.chord_tick(a);
            sl[ext].span.end_tick = sl.chord_tick(b);
            sl[ext].start = Some(l);
            sl[ext].notes = SpanNotes {
                start_note: sl[a].notes.first().copied(),
                end_note: sl[b].notes.first().copied(),
            };
        }
    }
    let number = match sl.options.verse_numbers.as_str() {
        "never" => false,
        "auto" => lanes
            .values()
            .any(|v| v.len() as f64 > sl.options.verse_number_auto_min),
        _ => true,
    };
    for verses in lanes.values_mut() {
        let label = number
            && verses.len() > 1
            && verses
                .values()
                .flatten()
                .all(|&l| sl[l].prefix().is_empty());
        for (&verse, ids) in verses.iter_mut() {
            ids.sort_by_key(|&l| sl.chord_tick(sl[l].chord));
            if label {
                sl[ids[0]].auto_prefix = format!("{verse}.");
            }
            for pair in ids.windows(2) {
                sl[pair[0]].next = Some(pair[1]);
                sl[pair[1]].prev = Some(pair[0]);
            }
        }
    }
}
