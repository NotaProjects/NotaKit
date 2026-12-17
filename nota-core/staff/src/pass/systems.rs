use super::*;

/// 硬断点已参与分行，换页同时开启下一谱行。
pub(super) fn build_systems_and_pages(score: &mut StaffLayout, input: &[Flow], new_system: &BTreeSet<usize>) {
    let mut new_page: HashSet<usize> = HashSet::new();

    for (i, flow) in input.iter().enumerate() {
        if *flow == Flow::Page {
            new_page.insert(i);
        }
    }
    for &i in new_system {
        if i > 0 && !score.measures[i].implicit && !score.measures[i].number.is_empty() {
            score.measures[i].show_bar_number = true;
        }
    }
    for i in 0..score.measures.len() {
        let mif = MeasId(i);
        let need_new_sys = score.systems.is_empty() || new_system.contains(&i);
        if !need_new_sys {
            let sys = SysId(score.systems.len() - 1);
            score[sys].measures.push(mif);
            score[mif].system = Some(sys);
        } else {
            let mut staves = Vec::new();
            for (pi, part) in score.parts.iter().enumerate() {
                for k in 0..part.staves.len() {
                    let st = SysStaff::new(PsRef { part: PartId(pi), sub: k });
                    staves.push(st);
                }
            }
            let sys = score.new_system(Sys {
                first_measure: i,
                measures: vec![mif],
                index: score.systems.len(),
                staves,
                ..Sys::default()
            });
            score[mif].system = Some(sys);
        }
    }

    for si in 0..score.systems.len() {
        let need_new_page = score.pages.is_empty() || new_page.contains(&score.systems[si].first_measure);
        if need_new_page {
            score.pages.push(MPage { systems: vec![SysId(si)], ..MPage::default() });
        } else {
            score.pages.last_mut().expect("有页").systems.push(SysId(si));
        }
    }
}

pub(super) fn default_distances(score: &mut StaffLayout) {
    // Default distances
    for sys in score.systems.iter_mut() {
        let mut first_visible = true;
        for st in sys.staves.iter_mut() {
            if !st.staff_visible {
                st.distance = 0.0;
                continue;
            }
            if first_visible {
                st.distance = 0.0;
                first_visible = false;
            } else if st.distance == 0.0 {
                st.distance = 80.0;
            }
        }
        if sys.distance == 0.0 {
            sys.distance = 80.0;
        }
    }

    // 系统距离换成页内绝对 y：每页首个系统的 top-system-distance 是绝对的，其余是离上一系统底的距离
    for pi in 0..score.pages.len() {
        let mut abs_y = 0.0;
        let mut prev_height = 0.0;
        for si in 0..score.pages[pi].systems.len() {
            let sys = score.pages[pi].systems[si];
            if si == 0 {
                abs_y = score[sys].distance; // already absolute
            } else {
                abs_y = abs_y + prev_height + score[sys].distance;
                score[sys].distance = abs_y;
            }
            prev_height = score[sys].height();
        }
    }
}
