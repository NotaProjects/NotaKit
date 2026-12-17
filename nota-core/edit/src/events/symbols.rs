use crate::session::Transaction;
use crate::Selection;
use nota_score::*;

impl Transaction {
    pub(crate) fn set_symbols(&mut self, symbols: Vec<String>) -> Result<()> {
        if let Body::Music(m) = &self.state.score.body {
            if !m.measures.is_empty() {
                return Err("独立符号与小节不能混排".into());
            }
            if symbols.is_empty() {
                return Ok(());
            }
        }
        if symbols.is_empty() {
            let mut empty = NotaScore::default();
            let part = &mut empty.music_mut()?.parts[0];
            part.id = self.ids.alloc();
            part.staves[0].id = self.ids.alloc();
            part.voices[0].id = self.ids.alloc();
            part.voices[0].staff = part.staves[0].id;
            self.state.score.body = empty.body;
        } else {
            self.state.score.body = Body::Symbols(
                symbols
                    .into_iter()
                    .map(|name| Symbol {
                        id: self.ids.alloc(),
                        args: vec![name],
                    })
                    .collect(),
            );
        }
        self.state.selection = Selection::default();
        Ok(())
    }

    // 光标绑定左侧符号。调整序列只为新符号分配 ID，撤销时可按原 ID 复位。
    pub(crate) fn splice_symbols(
        &mut self,
        at: usize,
        remove: usize,
        insert: Vec<String>,
    ) -> Result<()> {
        let cursor = at.checked_add(insert.len()).ok_or("符号位置越界")?;
        match &mut self.state.score.body {
            Body::Music(_) if at == 0 && remove == 0 => self.set_symbols(insert)?,
            Body::Music(_) => return Err("符号位置越界".into()),
            Body::Symbols(items) => {
                if at > items.len() || remove > items.len() - at {
                    return Err("符号位置越界".into());
                }
                items.splice(
                    at..at + remove,
                    insert.into_iter().map(|name| Symbol {
                        id: self.ids.alloc(),
                        args: vec![name],
                    }),
                );
                if items.is_empty() {
                    return self.set_symbols(vec![]);
                }
            }
        }
        if let Body::Symbols(items) = &self.state.score.body {
            self.state.selection = Selection {
                mark: items[..cursor].last().map(|item| item.id),
                ..Selection::default()
            };
        }
        Ok(())
    }

    pub(crate) fn delete_mark(&mut self, id: MarkId, cascade: bool) -> Result<()> {
        match &mut self.state.score.body {
            Body::Music(music) => {
                if !music.marks.iter().any(|m| m.id == id) {
                    return Err("找不到记号".into());
                }
                crate::references::remove_marks(music, &[id].into(), cascade)?;
            }
            Body::Symbols(symbols) => {
                let i = symbols
                    .iter()
                    .position(|s| s.id == id)
                    .ok_or("找不到符号")?;
                symbols.remove(i);
                if symbols.is_empty() {
                    self.set_symbols(vec![])?;
                }
            }
        }
        Ok(())
    }
}
