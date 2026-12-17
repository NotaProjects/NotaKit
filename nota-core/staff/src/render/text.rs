use super::*;

/// 按排版时算出的笔位落字。每个指法保留自己的命中框，不合并相邻和弦成员。
pub(super) fn draw_text_blocks(score: &StaffLayout, container: &mut Node, data: PmId, sub_staff: usize) {
    for &t in &score[data].text_blocks {
        let block = &score[t];
        if block.staff != sub_staff || block.ink.runs.is_empty() {
            continue;
        }
        let mut group = Node::group();
        if let Some(id) = block.mark_id {
            group.id = Some(Identity {
                id: Some(id),
                ..ident(IdentityKind::Annotation)
            });
            let data = group.data.get_or_insert_with(Default::default);
            data.insert("markId".into(), id.into());
            if let Some((c, note)) = block.finger {
                data.insert("noteId".into(), note.0.into());
                data.insert("eventId".into(), score[c].id.into());
            }
        }
        for &(i, pos) in &block.ink.runs {
            let it = &block.data[i];
            let mut tf = Node::text(&it.text, it.font.clone());
            tf.text_mut().color = BLACK;
            tf.m = Matrix33::from_affine([1.0, 0.0, 0.0, 1.0, block.x + pos.x, -block.y + pos.y]);
            group.push(tf);
        }
        container.push(group);
    }
}
