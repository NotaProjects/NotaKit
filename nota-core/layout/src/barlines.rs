//! Dolce 已决定小节线的位置和长度。将原谱的虚线样式交给 SVG 出口。
use nota_scene::scene::{Edge, IdentityKind, Node};
use nota_score::{Barline, Music};
use std::collections::HashSet;

#[derive(Default)]
pub struct DashedBars {
    measures: HashSet<u32>,
}

impl DashedBars {
    pub fn new(music: &Music) -> Self {
        let mut result = Self::default();
        for i in 0..music.measures.len() {
            if music.boundaries[i + 1].line == Barline::Dashed {
                result.measures.insert(i as u32);
            }
        }
        result
    }

    pub fn apply(&self, node: &mut Node) {
        if self.measures.is_empty() {
            return;
        }
        if let Some(id) = &node.id {
            if id.kind == IdentityKind::Barline
                && id.edge == Some(Edge::After)
                && id.measure.is_some_and(|i| self.measures.contains(&i))
            {
                mark_lines(node);
                return;
            }
        }
        for child in &mut node.k {
            self.apply(child);
        }
    }
}

fn mark_lines(node: &mut Node) {
    if node.line_ref().is_some() {
        node.add_class("dashed-bar");
    }
    for child in &mut node.k {
        mark_lines(child);
    }
}
