use super::BLACK;
use crate::model::{MeasId, PsRef, StaffLayout, SysId};
use crate::prims::translated;
use nota_scene::keysig::{key_name_of, key_name_of_fifths, KeyLabel, KeyLabelStyle};
use nota_scene::scene::Node;
use nota_scene::spacing::AccidentalSide;
use nota_scene::timesig::{TimeSigGlyph, KEY_METER_GAP_EM};
use nota_scene::Env;

fn changes(sl: &StaffLayout, m: MeasId, ps: PsRef) -> (bool, bool) {
    let mi = &sl[m];
    let staff = sl.part_staff(ps);
    let key = sl.options.show_key_change_jp
        && (mi.index == 0 || staff.key_change(&mi.offset))
        && mi.key_pos.is_some();
    let time = staff.time_change(&mi.offset) && mi.time_pos.is_some();
    (key, time)
}

pub(super) fn draw(score: &StaffLayout, sys: SysId, st: usize, m: MeasId) -> Option<Node> {
    if Some(st) != score[sys].staves.iter().position(|s| s.staff_visible) {
        return None;
    }
    let ps = score[sys].staves[st].part_staff;
    let (key, time) = changes(score, m, ps);
    (key || time).then(|| draw_jp_signatures(score, m, ps, st, sys, &score.env(), key, time))
}

pub(crate) fn header_room(score: &StaffLayout, sys: SysId, st: usize) -> f64 {
    if !score.mixed {
        return 0.;
    }
    let ps = score[sys].staves[st].part_staff;
    let needed = score[sys]
        .measures
        .iter()
        .any(|&m| changes(score, m, ps) != (false, false));
    if needed {
        score.signature_font.size * 1.65
    } else {
        0.
    }
}

/// 调号和拍号共享基线，各自保留独立的点击区域。
fn draw_jp_signatures(
    score: &StaffLayout,
    mif: MeasId,
    ps: PsRef,
    st: usize,
    sys: SysId,
    env: &Env,
    show_key: bool,
    show_time: bool,
) -> Node {
    let eng = &score.options;
    let mi = &score[mif];
    let key = score.part_staff(ps).get_key(&mi.offset);

    let x = if mif == score[sys].measures[0] {
        0.
    } else {
        score.signature_font.size * 0.25
    };

    let jp_font = &score.signature_font;
    let k = KeyLabel::new(
        key.tonic_degree.as_deref().unwrap_or("1"),
        &key.spelling
            .as_deref()
            .and_then(key_name_of)
            .unwrap_or_else(|| key_name_of_fifths(key.fifths)),
        &KeyLabelStyle {
            font: jp_font.clone(),
            music: eng.music_font.clone(),
            color: BLACK,
            prefix: Some(if mi.index != 0 {
                "转".into()
            } else {
                String::new()
            }),
            side: AccidentalSide::parse(eng.accidental_side.as_deref()),
            classes: Vec::new(),
            eq_pad: None,
        },
        env,
    );
    let mut grp = translated(x, 0.0);
    let mut bottom = 0.0_f64;
    if show_key {
        let mut label = Node::group();
        label.add_class(&format!("nk-key-{}", mi.source_index()));
        for it in k.items {
            label.push(it);
        }
        grp.push(label);
    }
    if show_time {
        let time = score.part_staff(ps).get_time(&mi.offset);
        let eq = jp_font.char_bound(env.mc, "=");
        let dx = if show_key {
            k.ink_right + jp_font.size * KEY_METER_GAP_EM
        } else {
            0.0
        };
        let center = (eq.top + eq.bottom) / 2.0;
        let mut meter = translated(dx, center);
        meter.add_class(&format!("nk-time-{}", mi.source_index()));
        let glyph = TimeSigGlyph::header(
            time.beats,
            time.beat_type,
            time.label.as_deref(),
            jp_font,
            score.score.print.fonts.contains_key("keyMeter"),
            BLACK,
            env,
        );
        bottom = bottom.max(center + glyph.box_().bottom);
        for item in glyph.items {
            meter.push(item);
        }
        grp.push(meter);
    }
    // 转调与变拍同占一个字组，避开本行的所有声部和弦柱、奏法和连线。
    let [above, _] = score.sys_staff_get_y_bound(sys, st);
    grp.set_y(-above - jp_font.size * 0.4 - bottom);
    grp
}
