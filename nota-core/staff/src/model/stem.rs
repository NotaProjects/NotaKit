use super::{get_anchor, ChordId, StaffLayout, XY};

impl StaffLayout<'_> {
    // Bravura 给的是符干外缘。SVG 描边沿中轴绘制，需向符头内收半个笔宽。
    fn head_stem_offset(&self, c: ChordId) -> Option<XY> {
        let ch = &self[c];
        let n = ch.stem_note();
        if !ch.rhythm_only()
            && self[n]
                .note
                .is_none_or(|note| note.head == nota_score::Notehead::Normal)
        {
            return None;
        }
        let anchors = get_anchor(self.meta, &self.note_symbol(n))?;
        let half = self.options.line_widths.stem / 2.;
        let (name, inset) = if ch.stem_up {
            ("stemUpSE", -half)
        } else {
            ("stemDownNW", half)
        };
        let [x, y] = *anchors.get(name)?;
        let space = self.options.music_font.size / 4.
            * if ch.grace() {
                self.options.grace_size
            } else {
                1.
            };
        Some(XY {
            x: x * space + inset,
            y: -y * space,
        })
    }

    /// 符干、符尾和符杠使用同一个横坐标。
    pub fn chord_stem_x(&self, c: ChordId) -> f64 {
        let ch = &self[c];
        let x = self[ch.stem_note()].x;
        if let Some(offset) = self.head_stem_offset(c) {
            return x + offset.x;
        }
        if ch.stem_up {
            x + 11.
        } else {
            x
        }
    }

    pub fn chord_stem_y(&self, c: ChordId) -> f64 {
        let tn = self[c].stem_note();
        let center = self.pm_staff_y(self[c].measure, self.note_staff(tn)) + self.note_cy(tn);
        center + self.head_stem_offset(c).map_or(0., |offset| offset.y)
    }

    /// 符尾高度仍从音头中心计算，换音头时保持符杠位置。
    pub fn chord_tail_y(&self, c: ChordId, add_mea_y: bool) -> f64 {
        let ch = &self[c];
        let tn = ch.tail_note();
        let mut res = self.note_cy(tn);
        if add_mea_y {
            res += self.pm_staff_y(ch.measure, self.note_staff(tn));
        }
        if ch.stem_up {
            res - ch.stem_len
        } else {
            res + ch.stem_len
        }
    }
}
