//! slur / tied 几何（SpanObj 静态方法，model.cpp:2582-2740）与「画在哪」（绘制与避让共用）。

use crate::tick::Fraction;
use nota_projection::base::geom::Point;
use nota_projection::base::js;
use nota_scene::arc::{arc_clear_shift, arc_rise, calc_slur_points, jp_arc_y, ArcObstacle, SlurStyle};

use super::*;
use crate::jprow::main_row;

mod layers;
mod obstacles;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pt2 {
    pub x: f64,
    pub y: f64,
}

/// 混排（五线谱层与简谱层）的弧线样式。
///
/// 这几个数原先是 `drawSlurTied` 里的字面量（`lw0 = 6`、纯黑、描边 0.7）——musicpp render.cpp:1076-1104 就是这么写死的。
/// 弧的几何与画法**与谱面那一路共用**，差别全在这个 style 上：
///
///   - `maxHeight`/`minHeight`/`flatSpan`/`flatRatio` **一律不设** → 退化成 musicpp 的
///     裸对数公式（那几条上下限与扁平长连音线是本项目为简谱加的，五线谱不要）。
///   - `side` 跟着符干走；简谱层恒为 `above = true`。
pub fn mixed_slur_style(above: bool) -> SlurStyle {
    SlurStyle {
        thickness: 6.0,
        color: 0xff000000u32 as f64,
        outline_width: Some(0.7),
        side_down: !above,
        ..SlurStyle::default()
    }
}

/// 一条弧在本系统里的两端（系统内坐标，y 相对第一谱表顶线、向下为正）与朝向。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcEnds {
    pub plx: f64,
    pub ply: f64,
    pub prx: f64,
    pub pry: f64,
    pub above: bool,
}

/// 五线谱弧离跨度里符头、符干尖留的空（tenths，半个谱线间距）。
pub const STAFF_ARC_GAP: f64 = 5.0;

/// 弧（连同月牙的厚度）画出来的纵向范围 [顶, 底]：几何与 `drawSlurTied` 同一份。
pub fn arc_extent(e: &ArcEnds) -> [f64; 2] {
    let style = mixed_slur_style(e.above);
    let pl = Point::new(e.plx, e.ply);
    let pr = Point::new(e.prx, e.pry);
    let (p0, p1, cos) = calc_slur_points(pl, pr, &style);
    let lw = style.thickness / cos / 2.0; // 回程两个控制点下压的量
    let top = js::min(
        cubic_min_y(pl.y, p0.y, p1.y, pr.y),
        cubic_min_y(pl.y, p0.y + lw, p1.y + lw, pr.y),
    );
    let bot = js::max(
        cubic_max_y(pl.y, p0.y, p1.y, pr.y),
        cubic_max_y(pl.y, p0.y + lw, p1.y + lw, pr.y),
    );
    [top, bot]
}

impl<'d> StaffLayout<'d> {
    /// 五线谱 slur/tied 锚点（SpanObj::slurTiedPos）。y 含谱表偏移（`pm_staff_y`），即按声部第一谱表量：
    /// 拿它算第二谱表起的纵向范围（`sys_staff_auto_extent`、轮廓、`pass.rs::system_lowest`）要折回本谱表。
    pub fn slur_tied_pos(&self, chl: Option<ChordId>, chr: Option<ChordId>, above: bool) -> (Pt2, Pt2) {
        let eng = &self.options;
        let mut pl = Pt2::default();
        let mut pr = Pt2::default();
        if let Some(c) = chl {
            pl.x = self.chord_stem_x(c) + self.pm_xpos(self[c].measure);
        }
        if let Some(c) = chr {
            pr.x = self.chord_stem_x(c) + self.pm_xpos(self[c].measure);
        }

        let near = chl.zip(chr).is_some_and(|(l, r)| self[l].end_tick == self[r].tick);

        let mut yoff = 5.0;
        let mut inc = 1.0;
        if above {
            inc = -1.0;
            yoff *= -1.0;
        }
        let stem_dist_dx = 3.0;
        let four = Fraction::int(4.0);
        if let Some(l) = chl {
            let ch = &self[l];
            if ch.stem_up == above {
                pl.y = self.chord_tail_y(l, true) + yoff;
                if f_lt(&ch.note_type(), &four) && ch.beams.is_empty() && near {
                    pl.y -= eng.slur_stem_dy * inc;
                    pl.x += stem_dist_dx;
                }
            } else {
                if !above {
                    pl.x -= 13.0;
                }
                pl.y = self.chord_stem_y(l) + yoff * 2.0;
            }
        }
        if let Some(r) = chr {
            let ch = &self[r];
            if ch.stem_up == above {
                pr.y = self.chord_tail_y(r, true) + yoff;
                if f_lt(&ch.note_type(), &four) && ch.beams.is_empty() && near {
                    pr.y -= eng.slur_stem_dy * inc;
                    pr.x -= stem_dist_dx;
                }
            } else {
                pr.y = self.chord_stem_y(r) + yoff * 2.0;
            }
        }
        if let (Some(l), Some(r)) = (chl, chr) {
            if self[l].stem_up != above || f_ge(&self[l].note_type(), &four) {
                if pl.y < pr.y && !above {
                    pl.y += inc * 3.0;
                }
                if self[r].stem_up != above {
                    pl.x += 5.0;
                }
            }
            if self[r].stem_up != above {
                if above {
                    pr.x += 7.0;
                } else {
                    pr.x -= 5.0;
                }
            }
        }
        if chl.is_none() {
            pl.y = pr.y;
        }
        if chr.is_none() {
            pr.y = pl.y;
        }
        (pl, pr)
    }

    /// 简谱层一个弧端点：数字墨心 x（系统坐标）与那一摞的墨迹顶（数字、高音点；`is_end` 时再算上临时记号——
    /// 起点的临时记号在弧外侧）。口径同另两条简谱路（engrave/arc）。返回 `(x, top)`。
    pub fn jp_arc_end(&self, ch: ChordId, is_end: bool) -> (f64, f64) {
        let x = crate::jprow::center(self, ch) + self.pm_xpos(self[ch].measure);
        let top = crate::jprow::digits(self, ch)
            .into_iter()
            .map(|(n, row)| row.top(self, n, is_end))
            .fold(main_row(self).ink_top, f64::min);
        (x, top)
    }

    /// 简谱层 slur/tied 锚点（SpanObj::slurTiedPosForJp）：简谱弧只看起止两个音，往上一道叠层的空（jpArcY）。
    /// `chl` 缺省 = 跨系统续过来的后半条、`chr` 缺省 = 接到下一系统的前半条（敞口那端的 x 由调用方给）。
    pub fn slur_tied_pos_for_jp(&self, chl: Option<ChordId>, chr: Option<ChordId>) -> (Pt2, Pt2) {
        let l0 = chl.map(|c| self.jp_arc_end(c, false));
        let r0 = chr.map(|c| self.jp_arc_end(c, true));
        let l = l0.or(r0).expect("两端至少有一个和弦");
        let r = r0.or(l0).expect("两端至少有一个和弦");
        let y = jp_arc_y(l.1, r.1, main_row(self).st.gap);
        (Pt2 { x: l.0, y }, Pt2 { x: r.0, y })
    }

    /// Tie（render.cpp::drawTied）在本系统里画出来的两端。本系统画不出来返回 None。
    pub fn tied_ends(&self, sys: SysId, obj: TiedId, force_nota: Option<Notation>) -> Option<ArcEnds> {
        let begin = self.sys_begin_tick(sys);
        let end = self.sys_end_tick(sys);
        let o = &self[obj];
        if f_ge(&o.span.start_tick, &end) {
            return None;
        }
        if f_lt(&o.span.end_tick, &begin) {
            return None;
        }

        let has_prev = f_lt(&o.span.start_tick, &begin);
        let has_next = f_ge(&o.span.end_tick, &end);

        let chl = self.tied_start_chord(obj);
        let chr = self.tied_end_chord(obj);
        let mut ntl = o.notes.start_note;
        let mut ntr = o.notes.end_note;

        if has_prev {
            ntl = None;
        } else if has_next {
            ntr = None;
        }

        let mut nota = self.note_part_staff(self[chl].notes[0]).get_notation(&self.chord_tick(chl));
        if let Some(f) = force_nota {
            nota = f;
        }

        let mut above = o.span.above;
        let (mut plx, mut prx) = (0.0, 0.0);
        let (mut ply, mut pry);

        if nota == Notation::JianPu || nota == Notation::Mixed {
            above = true;
            // 简谱弧跨系统两截都画（同另两条简谱路），敞口那端在下面补
            let (left, right) = if has_prev && has_next {
                (Some(chl), Some(chr))
            } else {
                ((!has_prev).then_some(chl), (!has_next).then_some(chr))
            };
            let (pl, pr) = self.slur_tied_pos_for_jp(left, right);
            plx = pl.x;
            ply = pl.y;
            prx = pr.x;
            pry = pr.y;
        } else {
            if let Some(n) = ntl {
                let rx = self.note_right_x_for_tie(n) + 3.0;
                plx = rx + self.pm_xpos(self[chl].measure);
            }
            if let Some(n) = ntr {
                prx = self[n].x - 3.0 + self.pm_xpos(self[chr].measure);
            }

            let nt = ntl.or(ntr).expect("延音线两端至少画一端");
            let ch = if ntl.is_some() { chl } else { chr };
            let stf_y = self.pm_staff_y(self[ch].measure, self.note_staff(nt));
            ply = self.note_cy(nt) + stf_y;
            pry = ply;

            if o.y_offset_type != 0.0 {
                ply -= o.y_offset_type * 8.0;
                pry = ply;
                let four = Fraction::int(4.0);
                let x_off_left = if f_lt(&self[chl].note_type(), &four) {
                    self[chl].stem_up != above
                } else {
                    true
                };
                if let Some(n) = ntl.filter(|_| x_off_left) {
                    plx = self.note_cx(n) + self.pm_xpos(self[chl].measure);
                }
                let x_off_right = if f_lt(&self[chr].note_type(), &four) {
                    self[chr].stem_up
                } else {
                    true
                };
                if let Some(n) = ntr.filter(|_| x_off_right) {
                    prx = self.note_cx(n) + self.pm_xpos(self[chr].measure);
                }
            }
        }

        let ms = &self[sys].measures;
        if has_prev {
            plx = self[ms[0]].data_pos;
        }
        if has_next {
            let last = ms[ms.len() - 1];
            prx = self.measure_xpos(last) + self[last].data_end;
        }

        let dy = if matches!(nota, Notation::JianPu | Notation::Mixed) {
            o.numeric_shift
        } else {
            o.staff_shift
        };
        Some(ArcEnds {
            plx,
            ply: ply + dy,
            prx,
            pry: pry + dy,
            above,
        })
    }

    /// slur 在本系统里画出来的两端（render.cpp::drawSlur）。本系统画不出来返回 None。
    pub fn slur_ends(&self, sys: SysId, slur: SlurId, force_nota: Option<Notation>) -> Option<ArcEnds> {
        self.resolve_slur(sys, slur, force_nota, &mut BTreeMap::new())
    }

    fn resolve_slur(
        &self,
        sys: SysId,
        slur: SlurId,
        force_nota: Option<Notation>,
        memo: &mut BTreeMap<SlurId, ArcEnds>,
    ) -> Option<ArcEnds> {
        if let Some(&e) = memo.get(&slur) {
            return Some(e);
        }
        let begin = self.sys_begin_tick(sys);
        let end = self.sys_end_tick(sys);
        let sl = &self[slur];
        if f_ge(&sl.span.start_tick, &end) {
            return None;
        }
        if f_lt(&sl.span.end_tick, &begin) {
            return None;
        }
        sl.notes.start_note?;

        let has_prev = f_lt(&sl.span.start_tick, &begin);
        let has_next = f_ge(&sl.span.end_tick, &end);

        let chl = if has_prev { None } else { Some(self.slur_start_chord(slur)) };
        let chr = if has_next { None } else { Some(self.slur_end_chord(slur)) };

        // 两端都不在本系统（跨三个以上系统的长弧，本系统是中段）：记法、声部照起音那个和弦；高低拿两端的音估
        // （端点坐标相对本系统，横向下面一律改成本系统数据区两头），跨度里本系统的音照常当障碍把整条推开
        let middle = chl.is_none() && chr.is_none();
        let ref_ch = chl.or(chr).unwrap_or_else(|| self.slur_start_chord(slur));
        let (pos_l, pos_r) = if middle {
            (Some(self.slur_start_chord(slur)), Some(self.slur_end_chord(slur)))
        } else {
            (chl, chr)
        };
        let mut nota = self
            .note_part_staff(self[ref_ch].notes[0])
            .get_notation(&self.chord_tick(ref_ch));
        if let Some(f) = force_nota {
            nota = f;
        }

        let numeric = nota == Notation::JianPu;
        let above = numeric || sl.span.above;
        let (pl, pr) = if numeric {
            self.slur_tied_pos_for_jp(pos_l, pos_r)
        } else {
            self.slur_tied_pos(pos_l, pos_r, above)
        };
        let ms = &self[sys].measures;
        let last = ms[ms.len() - 1];
        let plx = if has_prev { self[ms[0]].data_pos } else { pl.x };
        let prx = if has_next {
            self.measure_xpos(last) + self[last].data_end
        } else {
            pr.x
        };
        let edge = ArcEnds {
            plx,
            ply: pl.y,
            prx,
            pry: pr.y,
            above,
        };
        let obstacles = self.slur_obstacles(sys, slur, &edge, numeric, memo);
        let style = mixed_slur_style(above);
        let gap = if numeric {
            main_row(self).st.gap + style.thickness * 0.5
        } else {
            STAFF_ARC_GAP
        };
        let shift = arc_clear_shift(plx, pl.y, prx, pr.y, arc_rise(prx - plx, &style), above, &obstacles, gap);
        let e = ArcEnds {
            plx,
            ply: pl.y + shift,
            prx,
            pry: pr.y + shift,
            above,
        };
        memo.insert(slur, e);
        Some(e)
    }
}
