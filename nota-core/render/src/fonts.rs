use base64::{engine::general_purpose::STANDARD, Engine};
use std::fmt::Write;

const BRAVURA: &str = include_str!("../../../licenses/Bravura.txt");
const TINOS: &str = include_str!("../../../licenses/Tinos.txt");

pub fn embed(svg: &mut String) {
    let fonts: [(&str, bool, &str, &[u8], &str); 4] = [
        (
            "Bravura",
            false,
            "woff2",
            include_bytes!("../../scene/assets/Bravura.woff2"),
            BRAVURA,
        ),
        (
            "Bravura Text",
            false,
            "otf",
            include_bytes!("../../scene/assets/BravuraText.otf"),
            BRAVURA,
        ),
        (
            "NotaTinos",
            false,
            "woff2",
            include_bytes!("../../scene/assets/Tinos-Regular.woff2"),
            TINOS,
        ),
        (
            "NotaTinos",
            true,
            "woff2",
            include_bytes!("../../scene/assets/Tinos-Bold.woff2"),
            TINOS,
        ),
    ];
    // 只读本引擎生成的 text 起始标签。歌词中的尖括号已经转义。
    let used: std::collections::BTreeSet<_> = svg
        .split("<text ")
        .skip(1)
        .filter_map(|el| {
            let tag = el.split_once('>')?.0;
            let family = tag
                .split_once("font-family=\"")?
                .1
                .split([',', '"'])
                .next()?;
            Some((family, tag.contains("font-weight=\"bold\"")))
        })
        .collect();
    let mut style = String::new();
    let mut licenses = Vec::new();
    for (family, bold, format, bytes, license) in fonts {
        if !used.contains(&(family, bold)) {
            continue;
        }
        let weight = if bold { 700 } else { 400 };
        let data = STANDARD.encode(bytes);
        writeln!(style, r#"@font-face{{font-family:"{family}";font-weight:{weight};src:url("data:font/{format};base64,{data}")}}"#).unwrap();
        if !licenses.contains(&license) {
            licenses.push(license);
        }
    }
    if !style.is_empty() {
        let metadata = licenses
            .join("\n\n")
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let at = svg.find('>').unwrap() + 1;
        svg.insert_str(
            at,
            &format!("<style>{style}</style><metadata>{metadata}</metadata>"),
        );
    }
}
