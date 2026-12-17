//! 系统里的一行谱（`SysStaff`）与系统（`Sys`）。

use std::collections::HashMap;

use crate::tick::Fraction;
use nota_projection::base::js;
mod skyline;

use super::*;
use crate::jprow::VoiceBand;

/// 三次贝塞尔 B(t)（t∈\[0,1\]）在一个坐标分量上的最小值：比较端点与 B'(t)=0 的内部极值点。
pub fn cubic_min_y(p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
    let mut min = js::min(p0, p3);
    // B'(t)/3 = a t² + b t + c
    let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
    let b = 2.0 * (p0 - 2.0 * p1 + p2);
    let c = p1 - p0;
    let mut at = |t: f64| {
        if t <= 0.0 || t >= 1.0 {
            return;
        }
        let u = 1.0 - t;
        min = js::min(min, u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3);
    };
    if a.abs() < 1e-12 {
        if b.abs() > 1e-12 {
            at(-c / b);
        }
    } else {
        let d = b * b - 4.0 * a * c;
        if d >= 0.0 {
            let s = d.sqrt();
            at((-b + s) / (2.0 * a));
            at((-b - s) / (2.0 * a));
        }
    }
    min
}

/// 同上，最大值。
pub fn cubic_max_y(p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
    -cubic_min_y(-p0, -p1, -p2, -p3)
}

/// 谱表横向轮廓的分段宽（tenths，约一个符头）
pub const SKYLINE_BIN: f64 = 8.0;

/// 谱表横向轮廓（`skyline` 的产物）。
#[derive(Clone, Debug, PartialEq)]
pub struct Skyline {
    pub above: Vec<f64>,
    pub below: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct SysStaff {
    pub part_staff: PsRef,
    pub distance: f64,
    /// 与上一可见谱表不相碰的最小距离（自动铺排 `autoStaffDistances` 量的）；源谱版面档一页排不下时压到它为止
    pub min_distance: f64,
    pub staff_lines: f64,
    pub staff_scale: f64,
    pub staff_visible: bool,
    pub bands: Vec<VoiceBand>,
    pub lines: Vec<LineSegment>,
    pub min_y: f64,
    pub harmony_y: f64,
    pub has_harmony: bool,
}

impl SysStaff {
    pub fn new(part_staff: PsRef) -> SysStaff {
        SysStaff {
            part_staff,
            distance: 0.0,
            min_distance: 0.0,
            staff_lines: 5.0,
            staff_scale: 1.0,
            staff_visible: true,
            bands: Vec::new(),
            lines: Vec::new(),
            min_y: 0.0,
            harmony_y: 0.0,
            has_harmony: false,
        }
    }
    pub fn mixed_top(&self) -> f64 {
        self.bands.first().map_or(self.min_y, |b| b.top)
    }
    pub fn height(&self) -> f64 {
        self.staff_scale * (self.staff_lines - 1.0) * 10.0
    }
    pub fn part(&self) -> PartId {
        self.part_staff.part
    }
    pub fn sub_index(&self) -> usize {
        self.part_staff.sub
    }
}

#[derive(Clone, Debug, Default)]
pub struct Sys {
    pub index: usize,
    pub distance: f64,
    pub first_measure: usize,
    pub left_margin: f64,
    pub right_margin: f64,
    pub key_change_width: f64,
    pub time_change_width: f64,
    pub(crate) skyline_bins: usize,
    pub measures: Vec<MeasId>,
    pub staves: Vec<SysStaff>,
}

impl Sys {
    pub fn top(&self) -> f64 {
        self.distance
    }

    pub fn ypos(&self, stf: usize) -> f64 {
        let mut res = 0.0;
        for i in 0..=stf {
            if self.staves[i].staff_visible {
                res += self.staves[i].distance;
                if i < stf {
                    res += self.staff_height(i);
                }
            }
        }
        res
    }

    /// 声部 `p` 第 `sub` 行谱在系统里的 y
    pub fn ypos_part(&self, p: PartId, sub: usize) -> f64 {
        let mut res = 0.0;
        for stf in &self.staves {
            if !stf.staff_visible {
                continue;
            }
            res += stf.distance;
            if stf.part() == p && sub == stf.sub_index() {
                break;
            }
            res += stf.height();
        }
        res
    }

    pub fn height(&self) -> f64 {
        let mut res = 0.0;
        for i in 0..self.staves.len() {
            if self.staves[i].staff_visible {
                res += self.staff_height(i);
                res += self.staves[i].distance;
            }
        }
        res
    }

    pub fn staff_height(&self, i: usize) -> f64 {
        let stf = &self.staves[i];
        stf.staff_scale * (stf.staff_lines - 1.0) * 10.0
    }

    pub fn visible_staves(&self) -> usize {
        self.staves.iter().filter(|s| s.staff_visible).count()
    }
}

/// 一段 `put`（`skyline` 里的闭包）。
fn sky_put(above: &mut [f64], below: &mut [f64], n: usize, x0: f64, x1: f64, top: f64, bot: f64) {
    let b0 = js::max(0.0, (x0 / SKYLINE_BIN).floor());
    let b1 = js::min(n as f64 - 1.0, (x1 / SKYLINE_BIN).floor());
    let mut b = b0;
    while b <= b1 {
        let i = b as usize;
        above[i] = js::max(above[i], -top);
        below[i] = js::max(below[i], bot);
        b += 1.0;
    }
}

impl<'d> StaffLayout<'d> {
    pub fn new_system(&mut self, s: Sys) -> SysId {
        let id = SysId(self.systems.len());
        self.systems.push(s);
        id
    }

    // ───────── Sys ─────────

    pub fn sys_ypos(&self, s: SysId, stf: usize) -> f64 {
        self[s].ypos(stf)
    }

    pub fn sys_visible_staves_of(&self, s: SysId, grp: &PartGroup) -> (isize, isize) {
        let mut first: isize = -1;
        let mut last: isize = -1;
        for &p in &grp.parts {
            for (k, st) in self[p].staves.iter().enumerate() {
                if let Some((a, b)) = grp.staff_range {
                    if k < a || k > b {
                        continue;
                    }
                }
                let stf = st.order;
                if !self[s].staves[stf].staff_visible {
                    continue;
                }
                if first < 0 {
                    first = stf as isize;
                }
                last = stf as isize;
            }
        }
        (first, last)
    }

    pub fn sys_width(&self, s: SysId) -> f64 {
        let mut res = 0.0;
        for &m in &self[s].measures {
            res += self[m].width;
        }
        res
    }

    pub fn sys_overlap(&self, s: SysId, obj: &SpanObj) -> bool {
        let start = self.sys_begin_tick(s);
        let end = self.sys_end_tick(s);
        if f_ge(&obj.start_tick, &end) {
            return false;
        }
        if f_le(&obj.end_tick, &start) {
            return false;
        }
        true
    }

    pub fn sys_contains(&self, s: SysId, t: &Fraction) -> bool {
        let start = self.sys_begin_tick(s);
        let end = self.sys_end_tick(s);
        f_ge(t, &start) && f_le(t, &end)
    }

    pub fn sys_begin_tick(&self, s: SysId) -> Fraction {
        self[self[s].measures[0]].offset
    }
    pub fn sys_end_tick(&self, s: SysId) -> Fraction {
        let last = &self[*self[s].measures.last().expect("系统里有小节")];
        last.end_tick()
    }

    /// 跨 part 小节线分组（System::barlineGroups）：`(首行, 末行)`，次序是先各组、再落单的行。
    pub fn sys_barline_groups(&self, s: SysId) -> Vec<(usize, usize)> {
        let sys = &self[s];
        let mut single: Vec<usize> = Vec::new();
        let mut part_start: HashMap<PartId, usize> = HashMap::new();
        let mut part_end: HashMap<PartId, usize> = HashMap::new();
        let mut stf = 0usize;
        for (i, p) in self.parts.iter().enumerate() {
            part_start.insert(PartId(i), stf);
            stf += p.staves.len();
            part_end.insert(PartId(i), stf);
        }
        let mut pool: Vec<(usize, usize)> = Vec::new();
        let overlap_r = |a: (usize, usize), b: (usize, usize)| a.0 < b.1 && b.0 < a.1;
        for grp in &self.part_groups {
            if !grp.barline {
                continue;
            }
            let pa = grp.parts[0];
            let pb = grp.parts[grp.parts.len() - 1];
            let mut p = (part_start[&pa], part_end[&pb]);
            let mut i = pool.len();
            while i > 0 {
                i -= 1;
                if overlap_r(pool[i], p) {
                    p = (pool[i].0.min(p.0), pool[i].1.max(p.1));
                    pool.remove(i);
                }
            }
            pool.push(p);
        }
        for i in 0..sys.staves.len() {
            if sys.staves[i].staff_visible {
                single.push(i);
            }
        }
        let mut groups: Vec<(usize, usize)> = Vec::new();
        let set = |groups: &mut Vec<(usize, usize)>, k: usize, v: usize| match groups.iter_mut().find(|g| g.0 == k) {
            Some(g) => g.1 = v,
            None => groups.push((k, v)),
        };
        for p in &pool {
            let mut first: isize = -1;
            let mut last: isize = -1;
            for i in p.0..p.1 {
                single.retain(|&x| x != i);
                // 越界 panic
                if sys.staves[i].staff_visible {
                    if first < 0 {
                        first = i as isize;
                    }
                    last = i as isize;
                }
            }
            if first < 0 {
                continue;
            }
            set(&mut groups, first as usize, last as usize);
        }
        for it in single {
            set(&mut groups, it, it);
        }
        groups
    }

    /// Sibelius 行首调号变更的偏移（System::fixSibKeyChange）。
    pub fn sys_fix_sib_key_change(&mut self, s: SysId) {
        for i in 1..self[s].measures.len() {
            let m = self[s].measures[i];
            let cur = &mut self[m];
            if cur.key_pos.is_none() {
                continue;
            }
            let mut end_pos = 0.0;
            if let Some(c) = cur.clef_pos {
                end_pos = c;
            }
            let mut next_pos = cur.data_pos;
            if let Some(t) = cur.time_pos {
                next_pos = t;
            }
            cur.sib_key_offset = next_pos - end_pos;
        }
    }

    /// System::getYBound：[top, bot]。
    pub fn sys_get_y_bound(&self, s: SysId) -> [f64; 2] {
        let mut first: isize = -1;
        let mut last: isize = -1;
        for (idx, st) in self[s].staves.iter().enumerate() {
            if !st.staff_visible {
                continue;
            }
            if first < 0 {
                first = idx as isize;
            }
            last = idx as isize;
        }
        // 一行可见谱表都没有时 first / last 是 −1，取下标 panic
        let [top, _] = self.sys_staff_get_y_bound(s, first as usize);
        let [_, mut bot] = self.sys_staff_get_y_bound(s, last as usize);
        bot -= self[s].ypos(last as usize);
        [top + crate::overlay::header_room(self, s, first as usize), bot]
    }

    // ───────── SysStaff（`k` 是它在 `sys.staves` 里的下标） ─────────

    /// 和弦符号画出来的上下沿，相对 `HarmonyLayout.y`（向上为正）：`drawHarmony` 把基线放在 `y − descent`。
    pub fn harmony_band(&self) -> [f64; 2] {
        let eng = &self.options;
        let m = Font::new(eng.word_font.clone(), eng.harmony_size / self.scaling).metrics(self.mc);
        [-m.ascent - m.descent, -2.0 * m.descent]
    }

    /// 双排和弦上下两排的基线距（向上为正）：一个字身（`harmony_band` 上下沿之差）再加两成
    pub fn harmony_row_step(&self) -> f64 {
        let [top, bot] = self.harmony_band();
        (top - bot).abs() * 1.2
    }

    /// 和弦（含上排）这一条往上撑到的高度：有上排的多一个排距
    pub fn harmony_lift(&self, h: HarmId) -> f64 {
        if self[h].upper.is_some() { self.harmony_row_step() } else { 0.0 }
    }

    /// 第一个字形（`makeNumber(...)[0] ?? ""`）。
    fn first_glyph(s: &str) -> String {
        s.chars().next().map(String::from).unwrap_or_default()
    }

    /// 简谱各声部叠放在同一行的五线谱实际轮廓之上。
    pub fn sys_staff_calc_mixed_staff_y(&mut self, s: SysId, k: usize) {
        let ps = self[s].staves[k].part_staff;
        let pt = ps.part;
        let mixed = self.part_staff(ps).get_notation(&self.sys_begin_tick(s)) == Notation::Mixed;
        let min_y = self.sys_staff_auto_extent(s, k)[0];
        self.systems[s.0].staves[k].min_y = if mixed { min_y.min(-10.) } else { min_y };
        let has_harmony = self[s].measures.iter().any(|&m| {
            self[pt].measures.get(self[m].index).is_some_and(|&md| !self[md].harmonies.is_empty())
        });
        let bands = if mixed { self.mixed_bands(s, k) } else { Vec::new() };
        let st = &mut self.systems[s.0].staves[k];
        st.bands = bands;
        st.has_harmony = has_harmony;
        st.harmony_y = -st.mixed_top() + 8.;
    }

    /// SysStaff::getYBound（model.cpp:2745）。返回 [top, bot]（top 为上方延伸量，向上为正）。
    /// 自动铺排再并上 `autoExtent`。
    pub fn sys_staff_get_y_bound(&self, s: SysId, k: usize) -> [f64; 2] {
        let mut min_y = -60.0;
        let mut max_y = f64::NEG_INFINITY;
        let sys = &self[s];
        let stf = &sys.staves[k];
        let pt = stf.part_staff.part;
        let t0 = self[sys.measures[0]].offset;
        let t1 = self[*sys.measures.last().expect("系统里有小节")].end_tick();
        let nota = self.part_staff(stf.part_staff).get_notation(&t0);
        let mixed = nota == Notation::Mixed;
        if mixed {
            max_y = -stf.mixed_top();
        }
        let mut has_ending = false;
        for &e in &self[pt].endings {
            let sp = &self[e].span;
            if f_ge(&sp.start_tick, &t1) {
                continue;
            }
            if f_le(&sp.end_tick, &t0) {
                continue;
            }
            has_ending = true;
        }
        // 混排的房号排在简谱层之上（`drawEnding`：竖脚 20 + 离简谱层 16 + 房号与横线的余量），行距要给它留出来
        if has_ending && mixed {
            max_y += MIXED_ENDING_BAND;
        }
        let first = sys.first_measure;
        let cnt = sys.measures.len();
        for m in first..first + cnt {
            let mea = self[pt].measures[m];
            for &h in &self[mea].harmonies {
                // 自动铺排按真实字高（和弦字号按 scaling 折算后约 18 tenths）；带坐标的谱照 musicpp 的 10
                let mut y = self[h].y + self.harmony_lift(h) + self.harmony_band()[0];
                if has_ending {
                    y += 25.0;
                }
                if y > max_y {
                    max_y = y;
                }
            }
            for &l in &self[mea].lyrics {
                let lrc = &self[l];
                // 谱表上方的词往上撑
                if lrc.y > 0.0 {
                    if lrc.y + lrc.font.size > max_y {
                        max_y = lrc.y + lrc.font.size;
                    }
                    continue;
                }
                let y = lrc.y - 10.0;
                if y < min_y {
                    min_y = y;
                }
            }
            for &ti in &self[mea].text_blocks {
                let t = &self[ti];
                max_y = max_y.max(t.y - t.ink.bounds.top);
                min_y = f64::min(min_y, t.y - t.ink.bounds.bottom);
            }
        }
        if max_y == f64::NEG_INFINITY {
            max_y = 0.0;
        }
        let [top, bot] = self.sys_staff_auto_extent(s, k);
        max_y = js::max(max_y, -top);
        min_y = js::min(min_y, -bot);
        let mut room = [0_f64; 2];
        if !self.options.annotation_room.is_empty() {
            for m in first..first + cnt {
                for &c in &self[self[pt].measures[m]].chords {
                    if let Some(extra) = self.options.annotation_room.get(&self[c].id) {
                        room[0] = room[0].max(extra[0]);
                        room[1] = room[1].max(extra[1]);
                    }
                }
            }
        }
        [max_y + if mixed { 0. } else { room[0] }, min_y - room[1]]
    }
}
