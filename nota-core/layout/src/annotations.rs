//! 在 Dolce 分行后按命中表划分范围。每行独立标注，混排的两层共用事件 ID。
use nota_scene::{
    scene::{build::freeze, index::page_hits_geom, IdentityKind, Node, Page},
    Env,
};
use nota_projection::base::geom::Rect;
use std::collections::BTreeMap;
use std::collections::HashMap;

#[derive(Default, serde::Deserialize)]
pub struct Extras {
    spaces: HashMap<u32, f64>,
    #[serde(skip)]
    pub(super) empty: HashMap<u32, (u32, u32)>,
    annotations: Vec<Annotation>,
}

#[derive(serde::Deserialize)]
pub(super) struct Annotation {
    pub(super) kind: String,
    pub(super) ids: Vec<u32>,
    pub(super) args: Vec<String>,
}

impl Extras {
    fn identify_empty(&self, node: &mut Node) {
        if let Some(tag) = node.id.as_mut().filter(|t| t.kind == IdentityKind::Note) {
            if let Some(&(measure, voice)) = tag.id.and_then(|id| self.empty.get(&id)) {
                tag.id = Some(measure);
                let data = node.data.get_or_insert_with(Default::default);
                data.insert("measureId".into(), measure.into());
                data.insert("voiceId".into(), voice.into());
            }
        }
        for child in &mut node.k {
            self.identify_empty(child);
        }
    }

    pub fn add_space(&mut self, id: u32, mm: f64) {
        *self.spaces.entry(id).or_default() += mm;
    }

    pub fn annotate(&mut self, kind: &str, ids: Vec<u32>, args: Vec<String>) {
        self.annotations.push(Annotation { kind: kind.to_owned(), ids, args });
    }

    pub fn points(&self) -> HashMap<u32, f64> {
        self.spaces.iter().map(|(&id, mm)| (id, mm * 72. / 25.4)).collect()
    }

    // 在 Dolce 分页和谱表避让之前，把同一事件上叠加的记号按层累计。
    pub fn room(&self, view: &str) -> HashMap<u32, [f64; 2]> {
        let mut rooms = HashMap::new();
        for mark in &self.annotations {
            if !mark.visible(view, false) && !(view == "mixed" && mark.visible(view, true)) {
                continue;
            }
            let (up, down) = match mark.kind.as_str() {
                "figures" => (0., 5. + 14. * mark.args.len() as f64),
                "bracket" => (3., 3.),
                "circle" => (6., 6.),
                "tuplet" => (25., 0.),
                "caesura" | "turn" | "invertedTurn" | "8va" | "15ma" | "tremolo" | "glissando" => (20., 0.),
                "pedal" | "pedalUp" | "pedalLine" | "8vb" | "15mb" => (0., 22.),
                _ => continue,
            };
            for &id in &mark.ids {
                let entry = rooms.entry(id).or_insert([0., 0.]);
                entry[0] += up;
                entry[1] += down;
            }
        }
        rooms
    }

    pub fn apply(&self, page: &mut Page, view: &str, env: &Env) {
        if let Some(root) = page.root.as_mut().filter(|_| !self.empty.is_empty()) {
            self.identify_empty(root);
        }
        if self.annotations.is_empty() {
            return;
        }
        let (hits, _) = page_hits_geom(page, env);
        let mut notes = HashMap::new();
        let mut lyrics = HashMap::new();
        let mut obstacles: HashMap<i32, Vec<Rect>> = HashMap::new();
        for hit in &hits {
            if let (Some(tag), Some(ink)) = (&hit.id, hit.ink) {
                if matches!(tag.kind, IdentityKind::Annotation | IdentityKind::Slur |
                    IdentityKind::Syllable | IdentityKind::Deco | IdentityKind::Harmony)
                {
                    obstacles.entry(hit.up).or_default().push(ink);
                }
                if tag.kind == IdentityKind::Syllable {
                    if let Some(id) = tag.id {
                        let y = lyrics.entry(id).or_insert(ink.bottom);
                        *y = y.max(ink.bottom);
                    }
                }
            }
        }
        for hit in &hits {
            let (Some(tag), Some(ink), Some(m)) = (&hit.id, hit.ink, &hit.m) else {
                continue;
            };
            if tag.kind != IdentityKind::Note {
                continue;
            }
            let Some(id) = tag.id else { continue };
            let numeric = view == "original"
                || (view == "mixed" && !hit.data.as_ref().is_some_and(|d| d.contains_key("cx")));
            // 原样谱以数字高度为尺，五线谱的坐标是十分之一线距。
            let unit = if view == "original" {
                1.2
            } else if numeric {
                1.8
            } else {
                1.
            };
            let mut area = ink;
            if !numeric {
                area.top = area.top.min(m.mat[5]);
                area.bottom = area.bottom.max(m.mat[5] + 40.);
            }
            notes
                .entry(id)
                .or_insert_with(Vec::new)
                .push(((hit.up, numeric), area, unit));
        }
        let mut layers = Node::group();
        let mut occupied: BTreeMap<_, Vec<Rect>> = BTreeMap::new();
        for mark in &self.annotations {
            if mark.kind == "glissando" {
                let line = super::slides::slide(mark, &hits, view == "original");
                if !line.k.is_empty() {
                    layers.push(line);
                }
                continue;
            }
            let mut rows = BTreeMap::new();
            for id in &mark.ids {
                for &(key, ink, unit) in notes.get(id).into_iter().flatten() {
                    if !mark.visible(view, key.1) {
                        continue;
                    }
                    let (area, _) = rows.entry(key).or_insert((ink, unit));
                    *area = area.union(&ink);
                    if matches!(
                        mark.kind.as_str(),
                        "figures" | "pedal" | "pedalUp" | "pedalLine" | "8vb" | "15mb"
                    ) {
                        if let Some(&y) = lyrics.get(id) {
                            area.bottom = area.bottom.max(y);
                        }
                    }
                }
            }
            for (key, (mut area, unit)) in rows {
                let previous = occupied.entry(key).or_default();
                for other in previous.iter() {
                    if mark.kind != "caesura" && other.right >= area.left && other.left <= area.right {
                        area.top = area.top.min(other.top);
                        area.bottom = area.bottom.max(other.bottom);
                    }
                }
                let (mut group, mut extent) = mark.draw(area, unit, key.1, env);
                if let Some(ink) = obstacles.get(&key.0) {
                    let dy = mark.clearance(area, extent, ink, unit);
                    group.shift(0., dy);
                    extent = extent.offset(0., dy).union(&area);
                }
                group.add_class(&format!("nk-{}", mark.kind));
                previous.push(extent);
                layers.push(group);
            }
        }
        if layers.k.is_empty() {
            return;
        }
        freeze(&mut layers, env);
        let mut root = Node::group();
        if let Some(original) = page.root.take() {
            root.push(original);
        }
        root.push(layers);
        page.root = Some(root);
    }
}
