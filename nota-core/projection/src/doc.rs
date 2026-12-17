use crate::{
    base::{Msg, SourceSpan},
    str_enum,
};
use serde::{Deserialize, Serialize};
str_enum! {
    pub enum DiagnosticSeverity { Warning = "warning", Error = "error" }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]

pub struct Diagnostic {
    pub severity: DiagnosticSeverity,
    /// 机器可读短代码，如 "unknown-field"
    pub code: String,
    /// 给人看的提示：只有键与参数，显示时按界面语言出字（没有原文回退）
    pub msg: Msg,
    pub source: SourceSpan,
}

str_enum! {
    pub enum Accidental {
        Sharp = "sharp", Flat = "flat", Natural = "natural", DoubleSharp = "double-sharp", DoubleFlat = "double-flat",
    }
}

str_enum! {
    /// 小节线样式。取值同 MusicXML `<bar-style>`。
    pub enum BarStyle {
        Regular = "regular", Dotted = "dotted", Dashed = "dashed", Heavy = "heavy",
        LightLight = "light-light", LightHeavy = "light-heavy", HeavyLight = "heavy-light", HeavyHeavy = "heavy-heavy",
        Tick = "tick", Short = "short", NoStyle = "none",
    }
}

/// 速度：数字为 BPM，字符串为文字术语
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]

pub enum Tempo {
    Bpm(f64),
    Text(String),
}
