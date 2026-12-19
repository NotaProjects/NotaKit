//! 一次排版的谱行、拍位和来源。自动换行只改变小节分段。
use crate::notation::Label;
use nota_projection::view::ast::{Metadata, MusicElement, ScoreLine, TextLine};
use nota_score::Fraction;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Measure,
    Timed,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Slot {
    pub measure: usize,
    pub answer: Option<Answer>,
    pub continuation: bool,
    pub trailing: f64,
    pub start: Option<Fraction>,
    pub length: Option<Fraction>,
}
/// 一份文档的排版行视图
#[derive(Clone, Debug)]
pub struct LDoc {
    pub songs: Vec<LSong>,
}

#[derive(Clone, Debug)]
pub struct LSong {
    pub index: usize,
    pub metadata: Metadata,
    pub pages: Vec<LPage>,
}

#[derive(Clone, Debug)]
pub struct LPage {
    pub index: usize,
    pub groups: Vec<Rc<LGroup>>,
}

/// 一个系统（一组同时排的声部）
#[derive(Clone, Debug)]
pub struct LGroup {
    pub first: usize,
    pub index: usize,
    pub system: f64,
    pub texts: Vec<TextLine>,
    pub voices: Vec<Rc<LRow>>,
}

/// 一行：`ScoreLine` + 来源 + 身份表
#[derive(Clone, Debug)]
pub struct LRow {
    pub line: ScoreLine,
    pub slots: Vec<Slot>,
    pub labels: Vec<Label>,
    /// 同谱表内声部只在局部出现时，记录它实际占用的小节。
    pub local: std::collections::BTreeSet<usize>,
    pub bar_group: u32,
    pub brace: bool,
    /// 与 `line.elements` 平行：元素 id（可为补拍位的负临时号）
    pub ids: Vec<Option<i64>>,
    /// 与 `line.elements` 平行：内联层里各元素的 id（只登记模型里有的，即非负的）；不是内联层为空
    pub sub_ids: Vec<Vec<Option<i64>>>,
    /// 与 `line.lyrics` 平行：各音节的归属音 id
    pub owners: Vec<Vec<Option<i64>>>,
    /// 投影档：各符号所在那一遍的遍号（与 `line.elements` 平行）；简谱档为 None
    pub passes: Option<Vec<f64>>,
    /// 投影档：(第几遍, 本行第一个符号在这一遍里的下标)；元素 k 是这一遍第 首+k 个符号
    pub slot0: Option<(u32, u32)>,
}

impl LRow {
    /// 由一行与 `ids` 建 `sub_ids` / `owners`：内联层取层里的非负 id；第 k 个音节归行里第 k 个跟词（`lyric_anchor`）的音符 / 延音
    pub fn new(
        line: ScoreLine,
        slots: Vec<Slot>,
        ids: Vec<Option<i64>>,
        labels: Vec<Label>,
        bar_group: u32,
        brace: bool,
    ) -> LRow {
        let sub_ids = line
            .elements
            .iter()
            .map(|el| match el {
                MusicElement::InlineLayer(l) => (0..l.elements.len())
                    .map(|k| {
                        l.ids
                            .as_ref()
                            .and_then(|v| v.get(k).copied().flatten())
                            .filter(|id| *id >= 0)
                    })
                    .collect(),
                _ => vec![],
            })
            .collect();
        let anchors: Vec<usize> = line
            .elements
            .iter()
            .enumerate()
            .filter(|(_, el)| match el {
                MusicElement::Note(n) => n.lyric_anchor,
                MusicElement::Sustain(s) => s.lyric_anchor,
                _ => false,
            })
            .map(|(i, _)| i)
            .collect();
        let owners = line
            .lyrics
            .iter()
            .map(|l| {
                (0..l.syllables.len())
                    .map(|k| anchors.get(k).and_then(|&i| ids.get(i).copied().flatten()))
                    .collect()
            })
            .collect();
        LRow {
            line,
            slots,
            labels,
            local: Default::default(),
            bar_group,
            brace,
            ids,
            sub_ids,
            owners,
            passes: None,
            slot0: None,
        }
    }

    /// 行内第 `i` 个元素的 id
    pub fn id_at(&self, i: i64) -> Option<i64> {
        if i < 0 {
            return None;
        }
        self.ids.get(i as usize).copied().flatten()
    }
}
