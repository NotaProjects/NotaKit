//! 逐行处理圆滑线跨过的奏法与局部嵌套弧。同一轮求解只计算每条内弧一次。
use super::*;

impl StaffLayout<'_> {
    pub(super) fn slur_obstacles(
        &self,
        sys: SysId,
        outer: SlurId,
        edge: &ArcEnds,
        numeric: bool,
        memo: &mut BTreeMap<SlurId, ArcEnds>,
    ) -> Vec<ArcObstacle> {
        let above = edge.above;
        let anchor = self.slur_start_chord(outer);
        let part = self[self[anchor].measure].part;
        let span = &self[outer].span;
        let voice = self[anchor].voice_index;
        let mut out = Vec::new();
        for &mid in &self[sys].measures {
            let Some(&md) = self[part].measures.get(self[mid].index) else {
                continue;
            };
            let dx = self.measure_xpos(mid);
            for &c in &self[md].chords {
                let ch = &self[c];
                if !ch.visible() || ch.notes.is_empty() {
                    continue;
                }
                if numeric {
                    if ch.voice_index == voice {
                        let (x, y) = self.jp_arc_end(c, true);
                        out.push(ArcObstacle { x, y });
                    }
                    continue;
                }
                let tick = self.chord_tick(c);
                if tick < span.start_tick || tick > span.end_tick {
                    continue;
                }
                // 起止音的奏法也会伸到弧线里面。直接使用它们画出的横向边缘。
                for mark in &ch.notations {
                    if mark.above == above {
                        let y = if above { mark.ink.top } else { mark.ink.bottom };
                        let left = dx + mark.ink.left;
                        let right = dx + mark.ink.right;
                        for x in [left, right, edge.plx + 0.01, edge.prx - 0.01] {
                            if x >= left && x <= right {
                                out.push(ArcObstacle { x, y });
                            }
                        }
                    }
                }
                if tick == span.start_tick || tick == span.end_tick {
                    continue;
                }
                for &n in &ch.notes {
                    out.push(ArcObstacle {
                        x: dx + self.note_cx(n),
                        y: self.note_cy(n) + if above { -5. } else { 5. },
                    });
                }
                if !ch.rest() && ch.note_type() < Fraction::int(4.) && ch.stem_up == above {
                    out.push(ArcObstacle {
                        x: dx + self.chord_stem_x(c),
                        y: self.chord_tail_y(c, true),
                    });
                }
            }
        }
        let layer = Some(if numeric {
            Notation::JianPu
        } else {
            Notation::Normal
        });
        let inner = |sp: &SpanObj, c: ChordId| {
            sp.start_tick >= span.start_tick
                && sp.end_tick <= span.end_tick
                && if numeric {
                    self[c].voice_index == voice
                } else {
                    sp.above == above
                }
        };
        for &t in &self[part].tied {
            if inner(&self[t].span, self.tied_start_chord(t)) {
                if let Some(e) = self.tied_ends(sys, t, layer) {
                    add_arc(&mut out, e);
                }
            }
        }
        for &id in &self[part].slurs {
            let sp = &self[id].span;
            // 同起止的弧按源顺序分层，避免相互依赖。
            if (id >= outer && sp.start_tick == span.start_tick && sp.end_tick == span.end_tick)
                || !inner(sp, self.slur_start_chord(id))
            {
                continue;
            }
            if let Some(e) = self.resolve_slur(sys, id, layer, memo) {
                add_arc(&mut out, e);
            }
        }
        out
    }
}

/// 同起点的两条弧即使中点不交，靠近端点也可能重叠。按实际贝塞尔曲线取样。
fn add_arc(points: &mut Vec<ArcObstacle>, e: ArcEnds) {
    let style = mixed_slur_style(e.above);
    let (a, b, cos) = calc_slur_points(Point::new(e.plx, e.ply), Point::new(e.prx, e.pry), &style);
    let width = if e.above {
        0.
    } else {
        style.thickness * 0.5 / cos.abs().max(0.25)
    };
    for t in [0.04, 0.25, 0.5, 0.75, 0.96] {
        let u = 1. - t;
        let eval = |p: f64, a: f64, b: f64, q: f64| {
            u * u * u * p + 3. * u * u * t * a + 3. * u * t * t * b + t * t * t * q
        };
        points.push(ArcObstacle {
            x: eval(e.plx, a.x, b.x, e.prx),
            y: eval(e.ply, a.y + width, b.y + width, e.pry),
        });
    }
}
