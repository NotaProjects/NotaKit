//! 谱表共享的小节格、谱首与换号点。多小节休止只折叠显示索引。
use super::*;

/// 散拍中的拍重复可能无从计时。给未知时值留一个四分音符宽的格子，
/// 只记录后续事件的版面坐标，计时结果始终保留 None。
fn unresolved_extents(
    loc: &mut Locations,
    index: &ns::Index,
    timing: &ns::Timing,
) -> ns::Result<BTreeMap<ns::MeasureId, Fraction>> {
    let mut extents = BTreeMap::new();
    let mut cursors = BTreeMap::new();
    for id in &index.sequence {
        let t = timing.events[id];
        if t.start.is_some() && t.length.is_some() {
            continue;
        }
        let cursor = cursors
            .entry((t.measure, t.voice))
            .or_insert_with(Fraction::default);
        let offset = t
            .start
            .map(Fraction::from_whole)
            .transpose()?
            .unwrap_or_else(|| {
                loc.unresolved.insert(*id, *cursor);
                *cursor
            });
        *cursor = offset.checked_add(
            t.length
                .map(Fraction::from_whole)
                .transpose()?
                .unwrap_or(Fraction::int(1.)),
        )?;
        let end = extents.entry(t.measure).or_insert_with(Fraction::default);
        *end = (*end).max(*cursor);
    }
    Ok(extents)
}

pub(super) fn build(
    sl: &mut StaffLayout,
    loc: &mut Locations,
    m: &ns::Music,
    index: &ns::Index,
    t: &ns::Timing,
    derived: &Derived,
) -> ns::Result<()> {
    if m.measures.is_empty() {
        sl.new_measure();
        return Ok(());
    }
    let extents = unresolved_extents(loc, index, t)?;
    let mut at = Fraction::default();
    let mut i = 0;
    let hidden = sl.options.hidden.iter().any(|s| s == "barlines");
    let mut limit = BTreeMap::new();
    for mark in &m.marks {
        match mark.kind {
            ns::MarkKind::Point {
                anchor: ns::Anchor::Fixed(id, f),
                ..
            }
            | ns::MarkKind::Navigation {
                anchor: ns::Anchor::Fixed(id, f),
                ..
            } => {
                let max = limit.entry(id).or_default();
                *max = std::cmp::max(*max, f);
            }
            _ => {}
        }
    }
    while i < m.measures.len() {
        let bar = &m.measures[i];
        let count = derived.rests.get(&bar.id).copied().unwrap_or(1);
        let mid = sl.new_measure();
        let row = &mut sl[mid];
        row.ordinal = i;
        row.number = bar.number.clone().unwrap_or_default();
        row.show_bar_number = bar.number.is_some();
        row.offset = at;
        row.implicit = bar.pickup;
        if count > 1 {
            row.multi_rest = count as f64;
        }
        for b in &m.measures[i..i + count] {
            loc.measures.insert(b.id, mid);
            let total = b
                .voices
                .keys()
                .filter_map(|&v| t.total(b.id, v))
                .max()
                .unwrap_or_default();
            // 空小节、长音内部的固定记号需要独立的定位区间，不能把下小节换号覆写到本小节。
            let max = limit.get(&b.id).copied().unwrap_or_default();
            let duration = if total == ns::Fraction::ZERO || max >= total {
                t.capacity(b.id)
                    .unwrap_or(ns::Fraction::ONE)
                    .max(total)
                    .max(max)
            } else {
                total
            };
            let span = Fraction::from_whole(duration)?
                .max(extents.get(&b.id).copied().unwrap_or_default());
            row.dur = row.dur.checked_add(span)?;
        }
        at = row.offset.checked_add(row.dur)?;
        row.end = at;
        set_lines(
            row,
            m.boundaries[i].line,
            m.boundaries[i + count].line,
            hidden,
        );
        i += count;
    }
    Ok(())
}

fn set_lines(row: &mut MeasureLayout, a: ns::Barline, b: ns::Barline, hidden: bool) {
    use ns::Barline::*;
    if hidden {
        row.right_barline = Some(BarGlyph::None);
        return;
    }
    if matches!(a, Repeat { start: true, .. }) {
        row.forward = true;
        row.left_barline = Some(BarGlyph::ReverseFinal);
    }
    row.right_barline = match b {
        Double => Some(BarGlyph::Double),
        Final => Some(BarGlyph::Final),
        Hidden => Some(BarGlyph::None),
        Repeat { end: Some(_), .. } => {
            row.backward = true;
            Some(BarGlyph::Final)
        }
        _ => None,
    };
}

pub(super) fn breaks(sl: &StaffLayout, m: &ns::Music) -> Vec<ns::Flow> {
    sl.measures
        .iter()
        .map(|r| {
            m.boundaries
                .get(r.ordinal)
                .map(|b| b.flow)
                .unwrap_or_default()
        })
        .collect()
}

pub(super) fn groups(m: &ns::Music, staves: &[&ns::Staff], loc: &Locations) -> Vec<PartGroup> {
    let mut groups = vec![];
    for staff in staves {
        if !m.staff_groups.iter().any(|g| g.staves.contains(&staff.id)) {
            groups.push(PartGroup {
                parts: vec![loc.parts[&staff.id]],
                ..Default::default()
            });
        }
        for g in m
            .staff_groups
            .iter()
            .filter(|g| g.staves.first() == Some(&staff.id))
        {
            groups.push(PartGroup {
                number: g.id.0.to_string(),
                symbol: if g.brace {
                    GroupSymbol::Brace
                } else {
                    GroupSymbol::Bracket
                },
                barline: true,
                parts: g.staves.iter().map(|s| loc.parts[s]).collect(),
                ..Default::default()
            });
        }
    }
    groups
}
