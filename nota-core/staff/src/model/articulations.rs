//! 奏法以最终符干、符杠位置为准。先放贴近符头的奏法，再放弓法和延长号。
use super::*;
use nota_projection::base::geom::Rect;

impl NotationItem {
    pub fn wedge(&self) -> bool {
        is_glyph(&self.symbol, "articStaccatissimoAbove") || is_glyph(&self.symbol, "articStaccatissimoBelow")
    }

    fn bounds(&self, meta: &MetaData, size: f64) -> Rect {
        if self.wedge() {
            return if self.above {
                Rect::new(-2.7, -7.7, 2.7, 0.)
            } else {
                Rect::new(-2.7, 0., 2.7, 7.7)
            };
        }
        let Some(bb) = get_bbox(meta, &self.symbol) else {
            return Rect::default();
        };
        let scale = size * 0.25;
        Rect::new(
            bb.sw[0] * scale,
            -bb.ne[1] * scale,
            bb.ne[0] * scale,
            -bb.sw[1] * scale,
        )
    }
}

impl StaffLayout<'_> {
    /// 含奏法的纵向实际范围。弧线、歌词和谱表轮廓共享该范围。
    pub(crate) fn chord_extent(&self, c: ChordId) -> [f64; 2] {
        let mut edges = self.chord_heads_and_stem(c);
        for it in &self[c].notations {
            edges[0] = edges[0].min(it.ink.top);
            edges[1] = edges[1].max(it.ink.bottom);
        }
        edges
    }

    fn chord_heads_and_stem(&self, c: ChordId) -> [f64; 2] {
        let ch = &self[c];
        let mut top = f64::INFINITY;
        let mut bottom = f64::NEG_INFINITY;
        for &n in &ch.notes {
            top = top.min(self.note_cy(n) - 6.);
            bottom = bottom.max(self.note_cy(n) + 6.);
        }
        if !ch.rest() && ch.note_type() < Fraction::int(4.) {
            let tail = self.chord_tail_y(c, false);
            top = top.min(tail);
            bottom = bottom.max(tail);
        }
        [top, bottom]
    }

    pub(crate) fn pm_layout_notations(&mut self, md: PmId) {
        let mut occupied: Vec<Rect> = Vec::new();
        if self[md].chords.iter().all(|&c| self[c].notations.is_empty()) {
            return;
        }
        let sys = self.pm_system(md);
        let dx = self.pm_xpos(md);
        for &t in &self[self[md].part].tied {
            if self[self.tied_start_chord(t)].measure != md && self[self.tied_end_chord(t)].measure != md {
                continue;
            }
            if let Some(arc) = self.tied_ends(sys, t, Some(Notation::Normal)) {
                let [hi, lo] = arc_extent(&arc);
                occupied.push(Rect::new(arc.plx - dx, hi, arc.prx - dx, lo));
            }
        }
        for c in self[md].chords.clone() {
            if self[c].notations.is_empty() {
                continue;
            }
            let mut min = self[c].voice_index;
            let mut max = min;
            for &other in &self[md].chords {
                if self.chord_overlape(other, c) {
                    min = min.min(self[other].voice_index);
                    max = max.max(self[other].voice_index);
                }
            }
            let above = if min == max {
                !self[c].stem_up
            } else {
                self[c].voice_index == min
            };
            let [top, bottom] = self.chord_heads_and_stem(c);
            let x = crate::jprow::center(self, c);
            let size = self.options.music_font.size;
            self[c].notations.sort_by_key(|it| (it.is_fermata(), it.outside));
            for it in &mut self.chords[c.0].notations {
                let outside = it.outside || it.is_fermata();
                if !outside {
                    it.set_above(above);
                }
                let b = it.bounds(self.meta, size);
                it.x = x - (b.left + b.right) * 0.5;
                let left = it.x + b.left;
                let right = it.x + b.right;
                let mut edge = if it.above { top } else { bottom };
                if outside {
                    edge = if it.above { edge.min(0.) } else { edge.max(40.) };
                }
                for r in &occupied {
                    if r.right + 1. > left && r.left - 1. < right {
                        edge = if it.above {
                            edge.min(r.top)
                        } else {
                            edge.max(r.bottom)
                        };
                    }
                }
                let gap = if outside { 4. } else { 2.5 };
                it.y = if it.above {
                    edge - gap - b.bottom
                } else {
                    edge + gap - b.top
                };
                // 保持音、顿音在五线谱内落到间上。
                if !outside && b.height() <= 5. {
                    let center = it.y + (b.top + b.bottom) * 0.5;
                    if (0.0..=40.).contains(&center) {
                        let line = (center / 10.).round() * 10.;
                        if (center - line).abs() < b.height() * 0.5 + 1. {
                            it.y += line - center + if it.above { -5. } else { 5. };
                        }
                    }
                }
                it.ink = b.offset(it.x, it.y);
                occupied.push(it.ink);
            }
        }
    }
}
