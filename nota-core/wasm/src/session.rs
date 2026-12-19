//! One Rust session per mounted editor. Source and draft are independent storage modes.
use nota_edit::{Command, EditorSession};
use nota_score::{play_order, NotaScore, Result, View};
use nota_script::{equivalent, write_with_header};
use std::cell::OnceCell;
use wasm_bindgen::prelude::*;

pub(crate) fn read<T: serde::de::DeserializeOwned>(json: &str) -> Result<T> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}
pub(crate) fn json(value: &impl serde::Serialize) -> Result<String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

#[wasm_bindgen]
pub struct Session {
    pub(crate) editor: EditorSession,
    original: Option<String>,
    // 快照和宿主回写读取同一份规范谱码。原始文本仍单独保留其空白等写法。
    canonical: OnceCell<Result<String>>,
    explicit: bool,
    text_only: bool,
}

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str, text_only: bool) -> Result<Session> {
        Ok(Self {
            editor: EditorSession::new(crate::decode(source, false)?)?,
            original: Some(source.into()),
            canonical: OnceCell::new(),
            explicit: source.trim_start().starts_with('['),
            text_only,
        })
    }
    /// Failed parsing leaves the live selection, draft and undo stack intact.
    pub fn receive(&mut self, source: &str, json: bool) -> Result<bool> {
        if json {
            let score = crate::decode(source, true)?;
            // Vue 回传的对象可以有不同的键顺序或省略可选字段。内容相同就保留选区和历史。
            if &score == self.editor.score() {
                return Ok(false);
            }
            self.install(EditorSession::new(score)?)?;
            return Ok(true);
        }
        if self
            .source()
            .is_ok_and(|current| equivalent(&current, source))
        {
            self.original = Some(source.into());
            return Ok(false);
        }
        *self = Self::new(source, self.text_only)?;
        Ok(true)
    }
    pub fn set_text_only(&mut self, enabled: bool) {
        self.text_only = enabled;
    }
    pub fn source(&self) -> Result<String> {
        if let Some(s) = &self.original {
            return Ok(s.clone());
        }
        self.canonical()
    }
    pub fn canonical(&self) -> Result<String> {
        self.canonical
            .get_or_init(|| write_with_header(self.editor.score(), self.explicit))
            .clone()
    }
    pub fn playback(&self) -> Result<String> {
        crate::timeline(self.editor.score())
    }
    pub fn audition(&self, event: u32, preview: Option<String>) -> Result<String> {
        let change = match preview.as_deref().map(read::<Command>).transpose()? {
            Some(Command::SetPitch { note, pitch }) => Some((note, pitch)),
            None => None,
            _ => return Err("试听只接受临时改音".into()),
        };
        json(&nota_core::performance::audition(
            self.editor.score(),
            nota_score::EventId(event),
            change,
        )?)
    }
    pub fn order(&self) -> Result<Vec<u32>> {
        Ok(play_order(self.editor.score())?
            .into_iter()
            .map(|v| v as u32)
            .collect())
    }
    pub fn score(&self) -> Result<String> {
        json(self.editor.score())
    }
    pub fn draft(&self) -> Result<String> {
        json(&self.editor.draft())
    }
    pub fn restore(&mut self, data: &str) -> Result<()> {
        let editor = EditorSession::restore(read(data)?)?;
        self.install(editor)
    }
    pub fn replace_score(&mut self, data: &str) -> Result<()> {
        self.install(EditorSession::new(read(data)?)?)
    }
    /// 任意精确拍位的单次查询。编辑器连续操作优先复用快照中的批量索引。
    pub fn music_context(&self, position: &str) -> Result<String> {
        let score = self.editor.score();
        let timing = self.editor.document().timing()?;
        let index = nota_score::ContextIndex::new(score.music()?, &timing)?;
        json(&index.at(read(position)?)?)
    }
    pub fn snapshot(&self) -> Result<String> {
        #[derive(serde::Serialize)]
        struct Snapshot<'a> {
            score: &'a NotaScore,
            #[serde(serialize_with = "crate::snapshot::timing")]
            timing: &'a nota_score::Timing,
            contexts: nota_score::Contexts,
            selection: &'a nota_edit::Selection,
            undo: bool,
            redo: bool,
            staff_order: Vec<nota_score::StaffId>,
        }
        let e = &self.editor;
        let staff_order = match &e.score().body {
            nota_score::Body::Music(m) => m.ordered_staves()?.into_iter().map(|s| s.id).collect(),
            nota_score::Body::Symbols(_) => vec![],
        };
        let timing = e.document().timing()?;
        let contexts = match &e.score().body {
            nota_score::Body::Music(m) => nota_score::ContextIndex::new(m, &timing)?.data,
            _ => Default::default(),
        };
        json(&Snapshot {
            contexts,
            staff_order,
            score: e.score(),
            timing: &timing,
            selection: e.selection(),
            undo: e.can_undo(),
            redo: e.can_redo(),
        })
    }
    pub fn select(&mut self, selection: &str) -> Result<()> {
        self.editor.select(read(selection)?)
    }
    pub fn apply(&mut self, command: &str) -> Result<String> {
        let command: Command = read(command)?;
        // 文本会话在提交前验证整份谱码。结构化会话首次读取时再写出，失败仍可保留原谱。
        let mut written = None;
        let result = self.editor.apply_indexed(command, |score| {
            if self.text_only {
                written = Some(Ok(nota_script::write_validated(score, self.explicit)?));
            }
            Ok(())
        })?;
        if result.changed {
            self.reset_source(written);
        }
        json(&result)
    }
    pub fn display(&mut self, view: &str) -> Result<()> {
        let next = match view {
            "staff" => View::Staff,
            "single" => View::Single,
            "original" | "jianpu" => View::Jianpu,
            "mixed" => View::Mixed,
            _ => return Err("未知视图".into()),
        };
        if self.editor.score().view != next {
            self.editor.display(next);
            self.reset_source(None);
        }
        Ok(())
    }
    pub fn undo(&mut self) -> bool {
        if !self.editor.undo() {
            return false;
        }
        self.reset_source(None);
        true
    }
    pub fn redo(&mut self) -> bool {
        if !self.editor.redo() {
            return false;
        }
        self.reset_source(None);
        true
    }
}
impl Session {
    fn reset_source(&mut self, written: Option<Result<String>>) {
        self.original = None;
        self.canonical = written.map(OnceCell::from).unwrap_or_default();
    }

    fn install(&mut self, editor: EditorSession) -> Result<()> {
        let written = self
            .text_only
            .then(|| nota_script::write(editor.score()))
            .transpose()?;
        self.editor = editor;
        self.reset_source(written.map(Ok));
        self.explicit = false;
        Ok(())
    }
    pub(crate) fn output_check(&self) -> impl Fn(&NotaScore) -> Result<Option<String>> + 'static {
        let (text_only, explicit) = (self.text_only, self.explicit);
        move |score| {
            text_only
                .then(|| write_with_header(score, explicit))
                .transpose()
        }
    }

    pub(crate) fn preview(&self, cmd: &str) -> Result<NotaScore> {
        self.editor.preview(read(cmd)?)
    }
}

/// 旧的只读快照可以独立于当前会话写出。
#[wasm_bindgen]
pub fn snapshot_source(score: &str, explicit: bool) -> Result<String> {
    write_with_header(&read(score)?, explicit)
}

#[wasm_bindgen]
pub fn pitch_keyboard(key: &str, top: i16, numbered: bool, shift: i8) -> Result<String> {
    json(&nota_score::pitch_keyboard(key, top, numbered, shift)?)
}
#[wasm_bindgen]
pub fn pitch_input(
    key: &str,
    top: i16,
    reference: Option<i16>,
    name: &str,
    above: bool,
) -> Result<String> {
    use nota_score::Register;
    json(&nota_score::input_pitch(
        key,
        top,
        reference,
        read(name)?,
        if above {
            Register::Above
        } else {
            Register::Nearby
        },
    )?)
}
#[wasm_bindgen]
pub fn staff_pitch(position: i16, fifths: i8) -> Result<String> {
    json(&nota_score::staff_pitch(position, fifths)?)
}
#[wasm_bindgen]
pub fn semitone(pitch: &str, direction: i8) -> Result<String> {
    json(&read::<nota_score::Pitch>(pitch)?.semitone(direction)?)
}
