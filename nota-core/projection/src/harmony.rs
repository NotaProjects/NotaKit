/// 和弦文字开头的「字母 + 升降号」，前置后置都认。`left` = 升降号写在字母前面；`len` 是 UTF-16 长度。
#[derive(Clone, Debug, PartialEq)]
pub struct ChordStepAlter {
    pub step: char,
    pub acc: String,
    pub left: bool,
    pub len: usize,
}

pub fn chord_step_alter(s: &str) -> Option<ChordStepAlter> {
    let mut cs = s.chars();
    let c0 = cs.next()?;
    let c1 = cs.next();
    let is_acc = |c: char| matches!(c, '#' | '♯' | 'b' | '♭');
    let is_step = |c: char| ('A'..='G').contains(&c);
    if is_acc(c0) && c1.is_some_and(is_step) {
        return Some(ChordStepAlter {
            step: c1.unwrap(),
            acc: c0.to_string(),
            left: true,
            len: 2,
        });
    }
    if is_step(c0) {
        let acc = c1
            .filter(|c| is_acc(*c))
            .map(|c| c.to_string())
            .unwrap_or_default();
        let len = 1 + acc.encode_utf16().count();
        return Some(ChordStepAlter {
            step: c0,
            acc,
            left: false,
            len,
        });
    }
    None
}
