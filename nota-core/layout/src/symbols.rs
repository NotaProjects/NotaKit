//! 无谱线片段只排一行。编辑、只读和印刷共用字形、间距和命中坐标。
use nota_scene::{
    scene::{build::freeze, Dialect, Identity, IdentityKind, Node, Page},
    text::Font,
    Env,
};
use nota_score::Symbol;

// 行内排版的 1 em 为 12 个谱面单位。文字和力度共用西文基线，
// 不能依据单个词是否包含下伸部重新居中。
const EM: f64 = 12.;
const BASELINE: f64 = EM * 0.25;

pub(super) fn compose(items: &[Symbol], env: &Env) -> Result<Page, String> {
    let mut root = Node::group();
    let mut x = 0.;
    for (i, item) in items.iter().enumerate() {
        let name = item.args.first().ok_or("缺少符号名称")?;
        let label =
            nota_notation::symbols::label(name).ok_or_else(|| format!("未知符号 {name}"))?;
        let word = nota_notation::symbols::words(name).is_some();
        let font = if word {
            Font::new(super::SCORE_FONT, EM)
        } else {
            Font::new("Bravura", EM * 2.)
        };
        let ink = font.char_bound(env.mc, &label);
        let y = if word || nota_notation::symbols::dynamic(name).is_some() {
            BASELINE
        } else if name.ends_with("Note") || name == "dot" {
            // 音头与附点共基线，不按符干、符尾的包围盒居中。
            0.
        } else {
            -(ink.top + ink.bottom) / 2.
        };
        if i != 0 {
            x += if name == "dot" { 2.5 } else { 8. };
        }
        let mut text = Node::text(&label, font);
        text.set_x(x - ink.left);
        text.set_y(y);
        text.id = Some(Identity {
            kind: IdentityKind::Symbol,
            id: Some(item.id.0),
            pass: None,
            verse: None,
            edge: None,
            measure: None,
            also: None,
            end: None,
            slot: None,
        });
        root.push(text);
        x += ink.width();
    }
    freeze(&mut root, env);
    Ok(Page {
        dialect: Dialect::Mixed,
        cls: String::new(),
        w: x,
        h: 1.6 * EM,
        root: Some(root),
    })
}
