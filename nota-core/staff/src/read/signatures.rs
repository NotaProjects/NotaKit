//! 谱号、调号和拍号在谱首、小节起点及小节内部的变化。
use super::*;

fn clef(c: ns::Clef) -> ClefSig {
    let (name, line) = match c {
        ns::Clef::Treble => ("gClef", 2.),
        ns::Clef::Bass => ("fClef", 4.),
        ns::Clef::Alto => ("cClef", 3.),
        ns::Clef::Tenor => ("cClef", 4.),
        ns::Clef::Percussion => ("unpitchedPercussionClef1", 2.),
    };
    ClefSig {
        sign: gs(name),
        line,
    }
}
fn key(name: &str, cancel: f64) -> ns::Result<KeySig> {
    let mut tonic = name.trim_end_matches('m').chars();
    let letter = tonic.next().ok_or("缺少调名")?;
    Ok(KeySig {
        fifths: ns::fifths(name)?.into(),
        spelling: Some(format!("{}{letter}", tonic.as_str())),
        tonic_degree: name.ends_with('m').then(|| "6".into()),
        cancel,
    })
}
fn meter(m: &ns::Meter) -> Option<TimeSig> {
    use ns::Meter::*;
    Some(match m {
        None => return Option::None,
        Free => TimeSig {
            label: Some("free".into()),
            ..TimeSig::default()
        },
        Fixed { groups, unit } => TimeSig {
            beats: groups.iter().map(|&x| f64::from(x)).sum(),
            beat_type: (*unit).into(),
            label: (groups.len() > 1).then(|| {
                groups
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join("+")
            }),
            symbol: false,
        },
    })
}

pub(super) fn apply(
    sl: &mut StaffLayout,
    p: PartId,
    staff: &ns::Staff,
    m: &ns::Music,
    timing: &ns::Timing,
    loc: &Locations,
) -> ns::Result<()> {
    let part = &mut sl.parts[p.0];
    let ps = &mut part.staves[0];
    let start = Fraction::default();
    ps.clef.set(start, clef(staff.clef));
    ps.key.set(start, key(&m.key, 0.)?);
    if let Some(initial) = meter(&m.meter) {
        ps.time.set(start, initial);
    }
    for bar in &m.measures {
        let tick = sl.measures[loc.measures[&bar.id].0].offset;
        if let Some(name) = bar.key.as_deref() {
            let cancel = if bar.cancel {
                ps.get_key(&tick).fifths
            } else {
                0.
            };
            ps.key.set(tick, key(name, cancel)?);
        }
        if let Some(change) = bar.meter.as_ref().and_then(meter) {
            ps.time.set(tick, change);
        }
    }
    for mark in &m.marks {
        let ns::MarkKind::Point {
            scope: ns::Scope::Staff(id),
            name,
            args,
            anchor,
        } = &mark.kind
        else {
            continue;
        };
        if *id != staff.id || name != "toClef" {
            continue;
        }
        let c = match args.first().map(String::as_str) {
            Some("treble") => ns::Clef::Treble,
            Some("bass") => ns::Clef::Bass,
            Some("alto") => ns::Clef::Alto,
            Some("tenor") => ns::Clef::Tenor,
            Some("percussion") => ns::Clef::Percussion,
            _ => return Err("换谱号缺少有效谱号".into()),
        };
        let (bar, tick) = match *anchor {
            ns::Anchor::Start(id) => (id, Fraction::default()),
            ns::Anchor::Fixed(id, f) => (id, Fraction::from_whole(f)?),
            ns::Anchor::Before(id) => (timing.events[&id].measure, loc.offset(id, timing)?),
            _ => return Err("换谱号的位置无效".into()),
        };
        let mid = loc.measures[&bar].0;
        let md = part.measures[mid];
        let event = match anchor {
            ns::Anchor::Before(id) => Some(*id),
            _ => None,
        };
        sl.part_measures[md.0].clefs.insert(
            tick,
            ClefMark {
                id: mark.id,
                event,
                signature: clef(c),
            },
        );
    }
    // 在前小节末拍和后小节首拍各有换号时，两处都画，后者决定下一音。
    for &md in &part.measures {
        let pm = &sl.part_measures[md.0];
        for (tick, change) in &pm.clefs {
            ps.clef.set(
                sl.measures[pm.measure_info.0].offset.checked_add(*tick)?,
                change.signature.clone(),
            );
        }
    }
    Ok(())
}
