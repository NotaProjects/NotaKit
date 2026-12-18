use crate::Command;
use nota_score::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const HISTORY_LIMIT: usize = 100;
const DRAFT_VERSION: u16 = 1;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Selection {
    pub events: Vec<EventId>,
    pub note: Option<NoteId>,
    pub group: Option<GroupId>,
    pub measure: Option<MeasureId>,
    pub boundary: Option<BoundaryId>,
    pub mark: Option<MarkId>,
    pub voice: Option<VoiceId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    version: u16,
    score: NotaScore,
    ids: Ids,
}

#[derive(Clone, Debug, Serialize)]
pub struct EditResult {
    pub changed: bool,
    pub warnings: Vec<String>,
    pub selection: Selection,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct State {
    pub score: NotaScore,
    pub selection: Selection,
}

pub(crate) struct Transaction {
    pub state: State,
    pub ids: Ids,
    pub warnings: Vec<String>,
}

pub struct EditorSession {
    state: State,
    // 编号进度不参与撤销。撤销后输入新音不能复用此前发给宿主的编号。
    ids: Ids,
    past: VecDeque<State>,
    future: Vec<State>,
    pub(crate) positions: std::sync::OnceLock<crate::intents::Positions>,
}

impl EditorSession {
    pub fn new(score: NotaScore) -> Result<Self> {
        score.validate()?;
        Ok(Self::init(score.ids(), score))
    }

    fn init(ids: Ids, score: NotaScore) -> Self {
        Self {
            state: State {
                score,
                selection: Selection::default(),
            },
            ids,
            past: VecDeque::new(),
            future: Vec::new(),
            positions: Default::default(),
        }
    }

    pub fn score(&self) -> &NotaScore {
        &self.state.score
    }

    /// 临时切换查看层与乐谱编辑分开。撤销改音时仍留在当前视图。
    pub fn display(&mut self, view: View) {
        self.state.score.view = view;
        for state in self.past.iter_mut().chain(&mut self.future) {
            state.score.view = view;
        }
    }

    pub fn selection(&self) -> &Selection {
        &self.state.selection
    }

    pub fn select(&mut self, mut selection: Selection) -> Result<()> {
        let mut seen = std::collections::BTreeSet::new();
        selection.events.retain(|e| seen.insert(*e));
        if selection.cleaned(self.score())? != selection {
            return Err("选区引用的对象不存在".into());
        }
        self.state.selection = selection;
        Ok(())
    }

    pub fn draft(&self) -> Draft {
        Draft {
            version: DRAFT_VERSION,
            score: self.state.score.clone(),
            ids: self.ids.clone(),
        }
    }

    pub fn restore(draft: Draft) -> Result<Self> {
        if draft.version != DRAFT_VERSION {
            return Err("不支持的草稿版本".into());
        }
        draft.score.validate()?;
        if draft.ids.0 < draft.score.ids().0 || draft.ids.0 >= u32::MAX / 2 {
            return Err("草稿编号进度无效".into());
        }
        Ok(Self::init(draft.ids, draft.score))
    }

    pub fn apply(&mut self, command: Command) -> Result<EditResult> {
        self.apply_checked(command, |_| Ok(()))
    }

    /// 仅存文本的宿主可在提交前检查该格式是否能完整写回。
    pub fn apply_checked(
        &mut self,
        command: Command,
        check: impl FnOnce(&NotaScore) -> Result<()>,
    ) -> Result<EditResult> {
        let mut tx = self.prepare(command)?;
        let changed = tx.state.score != self.state.score;
        if changed {
            check(&tx.state.score)?;
            self.positions.take();
            self.ids = tx.ids;
            self.future.clear();
            if self.past.len() == HISTORY_LIMIT {
                self.past.pop_front();
            }
            self.past
                .push_back(std::mem::replace(&mut self.state, tx.state));
        } else {
            self.state.selection = std::mem::take(&mut tx.state.selection);
        }
        Ok(EditResult {
            changed,
            warnings: tx.warnings,
            selection: self.selection().clone(),
        })
    }

    /// 连续拖动的每一帧都基于未修改的会话生成，结束后只提交一次。
    pub fn preview(&self, command: Command) -> Result<NotaScore> {
        Ok(self.prepare(command)?.state.score)
    }

    fn prepare(&self, command: Command) -> Result<Transaction> {
        let mut tx = Transaction {
            state: self.state.clone(),
            ids: self.ids.clone(),
            warnings: vec![],
        };
        tx.run(command, self.score())?;
        tx.state.score.validate()?;
        tx.state.selection = tx.state.selection.cleaned(&tx.state.score)?;
        Ok(tx)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.past.pop_back() else {
            return false;
        };
        self.positions.take();
        self.future
            .push(std::mem::replace(&mut self.state, previous));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.future.pop() else {
            return false;
        };
        self.positions.take();
        self.past
            .push_back(std::mem::replace(&mut self.state, next));
        true
    }
}
