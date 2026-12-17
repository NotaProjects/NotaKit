//! 逐列记录谱表的上下边缘，混排、文字避让和分页都用实际墨迹范围。
use super::*;

impl StaffLayout<'_> {
    /// 横向排版完成后统一检查，单份上下轮廓合计最多占 4 MiB。
    pub(crate) fn prepare_skylines(&mut self) -> nota_score::Result<()> {
        const MAX_BINS: usize = 262_144;
        for i in 0..self.systems.len() {
            let width = self.sys_width(SysId(i));
            if !(0.0..=SKYLINE_BIN * MAX_BINS as f64).contains(&width) {
                return Err("谱行过宽，无法排版，请检查连音时值或分行".into());
            }
            self.systems[i].skyline_bins = (width / SKYLINE_BIN).ceil().max(1.) as usize;
        }
        Ok(())
    }

    pub fn sys_staff_auto_extent(&self, s: SysId, k: usize) -> [f64; 2] {
        let sky = self.sys_staff_skyline(s, k, true);
        let top = -sky.above.into_iter().fold(0., f64::max);
        let bottom = sky.below.into_iter().fold(self[s].staves[k].height(), f64::max);
        [top, bottom]
    }

    /// notes_only 跳过会在后面放置的文字、歌词和和弦名。
    pub fn sys_staff_skyline(&self, s: SysId, k: usize, notes_only: bool) -> Skyline {
        let eng = &self.options;
        let stf = &self[s].staves[k];
        let pt = stf.part_staff.part;
        let sub = stf.part_staff.sub;
        let width = self.sys_width(s);
        let n = self[s].skyline_bins;
        let mut above = vec![0.0; n];
        let mut below = vec![stf.height(); n];
        // y 为 cy 口径（向下为正、顶线 0）
        let band = self.harmony_band()[0];
        let meta = self.meta;
        for &mif in &self[s].measures {
            let Some(&md) = self[pt].measures.get(self[mif].index) else {
                continue;
            };
            let x0 = self.measure_xpos(mif);
            let x1 = x0 + self[mif].width;
            for &c in &self[md].chords {
                let ch = &self[c];
                if !ch.visible() || ch.notes.first().map(|&n| self.note_staff(n)) != Some(sub) {
                    continue;
                }
                let [hi, lo] = self.chord_extent(c);
                let x = x0 + self[ch.notes[0]].x;
                // 临时记号在符头左边，符尾在右边：左让一个半符头、右让一个
                sky_put(&mut above, &mut below, n, x - 18.0, x + 14.0, hi, lo);
                for item in &ch.notations {
                    let b = item.ink.offset(x0, 0.);
                    sky_put(&mut above, &mut below, n, b.left, b.right, b.top, b.bottom);
                }
            }
            if notes_only {
                continue;
            }
            for &l in &self[md].lyrics {
                let lrc = &self[l];
                if self.lyric_staff(l) != sub as f64 || lrc.x < 0.0 {
                    continue;
                }
                let lx = x0 + lrc.x + lrc.x_offset; // 字的左缘（`updateWidth` 把居中折进了 xOffset）
                                                    // 谱表上方的词（`lrc.y` 是基线、向上为正）：字顶约在基线上一个字号
                if lrc.y > 0.0 {
                    sky_put(
                        &mut above,
                        &mut below,
                        n,
                        lx - 2.0,
                        lx + lrc.width + 2.0,
                        -(lrc.y + lrc.font.size),
                        40.0,
                    );
                } else {
                    // 下沿取字体的下伸（汉字墨迹只沉到基线下一点，从前一律 +10 把谱表间距撑大，破碎 49 小节那行）
                    let desc = lrc.font.metrics(self.mc).descent;
                    sky_put(
                        &mut above,
                        &mut below,
                        n,
                        lx - 2.0,
                        lx + lrc.width + 2.0,
                        40.0,
                        -lrc.y + js::min(10.0, desc),
                    );
                }
            }
            for &ti in &self[md].text_blocks {
                let t = &self[ti];
                if t.staff != sub {
                    continue;
                }
                let tx = x0
                    + t.x
                    + if self.data_x_placed {
                        0.
                    } else {
                        self.measure_get_ent_pos(mif, &t.offset)
                    };
                let b = t.ink.bounds.offset(tx, -t.y);
                sky_put(
                    &mut above,
                    &mut below,
                    n,
                    b.left - 2.,
                    b.right + 2.,
                    b.top,
                    b.bottom,
                );
            }
            for &h in &self[md].harmonies {
                sky_put(
                    &mut above,
                    &mut below,
                    n,
                    x0,
                    x1,
                    -(self[h].y + band + self.harmony_lift(h)),
                    40.0,
                );
            }
        }
        let off = if sub != 0 {
            self[pt]
                .measures
                .get(self[s].first_measure)
                .map_or(0.0, |&md| self.pm_staff_y(md, sub))
        } else {
            0.0
        };
        let mut arcs: Vec<Option<ArcEnds>> = Vec::new();
        for &t in &self[pt].tied {
            if self[t].notes.start_note.map(|n| self.note_staff(n)) == Some(sub) {
                arcs.push(self.tied_ends(s, t, Some(Notation::Normal)));
            }
        }
        // 跨谱表的弧（两端不在同一谱表：钢琴左手琶音连进右手谱表）两端跟着谱表走，不是谱表之间要让开的东西
        for &sl in &self[pt].slurs {
            let sn = self[sl].notes.start_note.map(|n| self.note_staff(n));
            let en = self[sl].notes.end_note;
            if sn == Some(sub) && en.is_none_or(|e| self.note_staff(e) == sub) {
                arcs.push(self.slur_ends(s, sl, Some(Notation::Normal)));
            }
        }
        for e in arcs.into_iter().flatten() {
            let [a, b] = arc_extent(&e);
            sky_put(
                &mut above,
                &mut below,
                n,
                js::min(e.plx, e.prx),
                js::max(e.plx, e.prx),
                if e.above { a - off - 2.0 } else { 40.0 },
                if e.above { 0.0 } else { b - off + 2.0 },
            );
        }
        for line in &stf.lines {
            let b = line.ink;
            sky_put(
                &mut above,
                &mut below,
                n,
                b.left,
                b.right,
                b.top - 1.,
                b.bottom + 1.,
            );
        }
        let fs_scale = eng.music_font.size / 40.0;
        for &t in &self[pt].tuplets {
            let tp = &self[t];
            if tp.notes.start_note.map(|n| self.note_staff(n)) != Some(sub)
                || !self.sys_contains(s, &tp.span.start_tick)
                || !self.sys_contains(s, &tp.span.end_tick)
            {
                continue;
            }
            let [ly, ry] = self.tuplet_staff_ends(t);
            let g0 = Self::first_glyph(&Tuplet::make_number(tp.actual as f64));
            let half = (smufl_top(meta, &g0) - smufl_bottom(meta, &g0)) * fs_scale / 2.0 + 2.0;
            let y = (ly + ry) / 2.0;
            sky_put(
                &mut above,
                &mut below,
                n,
                0.0,
                width,
                if tp.span.above { y - half } else { 40.0 },
                if tp.span.above { 0.0 } else { y + half },
            );
        }
        Skyline { above, below }
    }
}
