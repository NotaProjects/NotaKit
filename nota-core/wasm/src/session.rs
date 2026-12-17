//! One Rust session per mounted editor. Source and draft are independent storage modes.
use nota_edit::{Command, EditorSession};
use nota_score::{play_order, timing, NotaScore, Result, View};
use nota_script::{equivalent, write_with_header};
use wasm_bindgen::prelude::*;

fn read<T: serde::de::DeserializeOwned>(json: &str) -> Result<T> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}
fn json(value: &impl serde::Serialize) -> Result<String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

#[wasm_bindgen]
pub struct Session {
    pub(crate) editor: EditorSession,
    original: Option<String>,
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
        write_with_header(self.editor.score(), self.explicit)
    }
    pub fn canonical(&self) -> Result<String> {
        write_with_header(self.editor.score(), self.explicit)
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
    pub fn snapshot(&self) -> Result<String> {
        #[derive(serde::Serialize)]
        struct Snapshot<'a> {
            score: &'a NotaScore,
            timing: nota_score::Timing,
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
        json(&Snapshot {
            staff_order,
            score: e.score(),
            timing: timing(e.score())?,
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
        let result = self.editor.apply_checked(command, |score| {
            if self.text_only {
                write_with_header(score, self.explicit)?;
            }
            Ok(())
        })?;
        if result.changed {
            self.original = None;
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
            self.original = None;
        }
        Ok(())
    }
    pub fn undo(&mut self) -> bool {
        if !self.editor.undo() {
            return false;
        }
        self.original = None;
        true
    }
    pub fn redo(&mut self) -> bool {
        if !self.editor.redo() {
            return false;
        }
        self.original = None;
        true
    }
}
impl Session {
    fn install(&mut self, editor: EditorSession) -> Result<()> {
        if self.text_only {
            nota_script::write(editor.score())?;
        }
        self.editor = editor;
        self.original = None;
        self.explicit = false;
        Ok(())
    }
    pub(crate) fn preview(&self, cmd: &str) -> Result<NotaScore> {
        self.editor.preview(read(cmd)?)
    }
}

#[wasm_bindgen]
pub fn numbered_pitch(key: &str, degree: u8, shift: i8) -> Result<String> {
    json(&nota_score::degree_pitch(key, degree, shift)?)
}
