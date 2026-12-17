//! 每个和弦音可独立换符头。时值决定空心或实心，音高仍由原单音决定。
use super::{gs, smufl_width, ChordLayout, NoteId, StaffLayout};
use nota_score::{EventKind, Notehead};

impl ChordLayout<'_> {
    pub(super) fn head_symbol(&self, head: Notehead) -> String {
        use Notehead::*;
        let glyphs = match head {
            Normal => ["noteheadWhole", "noteheadHalf", "noteheadBlack"],
            X => ["noteheadXWhole", "noteheadXHalf", "noteheadXBlack"],
            Plus => ["noteheadPlusWhole", "noteheadPlusHalf", "noteheadPlusBlack"],
            CircleX => [
                "noteheadCircleXWhole",
                "noteheadCircleXHalf",
                "noteheadCircleX",
            ],
            Diamond => [
                "noteheadDiamondWhole",
                "noteheadDiamondHalf",
                "noteheadDiamondBlack",
            ],
            Triangle => [
                "noteheadTriangleDownWhole",
                "noteheadTriangleDownHalf",
                "noteheadTriangleDownBlack",
            ],
            Square => [
                "noteheadSquareWhite",
                "noteheadSquareWhite",
                "noteheadSquareBlack",
            ],
            Slash => [
                "noteheadSlashWhiteWhole",
                "noteheadSlashWhiteHalf",
                "noteheadSlashHorizontalEnds",
            ],
            SlashDiamond => [
                "noteheadSlashWhiteWhole",
                "noteheadSlashDiamondWhite",
                "noteheadSlashVerticalEnds",
            ],
        };
        let unit = self.event.and_then(|e| e.duration).map_or(4, |d| d.unit);
        gs(glyphs[match unit {
            1 => 0,
            2 => 1,
            _ => 2,
        }])
    }

    pub fn rhythm_only(&self) -> bool {
        self.event.is_some_and(|e| e.kind == EventKind::Rhythm)
    }
}

impl StaffLayout<'_> {
    pub fn note_symbol(&self, n: NoteId) -> String {
        let chord = &self[self[n].chord];
        match self[n].note {
            Some(note) => chord.head_symbol(note.head),
            None => chord.sym(),
        }
    }

    pub fn head_width(&self, n: NoteId) -> f64 {
        smufl_width(self.meta, &self.note_symbol(n))
    }

    /// 不同宽度的符头共用一根符干，二度与同度按翻转后的方向贴边。
    pub fn chord_apply_flip_offset(&mut self, c: super::ChordId) {
        let chord = &self[c];
        if chord.rest() || chord.notes.len() < 2 {
            return;
        }
        let anchor = chord.stem_note();
        let width = self.head_width(anchor);
        let up = chord.stem_up;
        let whole = chord
            .event
            .and_then(|e| e.duration)
            .is_some_and(|d| d.unit == 1);
        for i in 0..self[c].notes.len() {
            let n = self[c].notes[i];
            let own = self.head_width(n);
            self[n].x += match (up, self[n].flipped) {
                (true, true) => width,
                (false, true) => -own,
                (_, false) if whole => (width - own) / 2.,
                (true, false) => width - own,
                (false, false) => 0.,
            };
        }
    }
}
