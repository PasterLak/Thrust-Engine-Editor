use crate::document::Thing;
use crate::signals::{PART, connection};
use crate::work::Work;
use serde_json::{Map, Value, json};
use std::sync::Arc;

pub const KINDS: [&str; 8] = [
    "button", "label", "image", "panel", "bar", "slider", "field", "menu",
];
pub const LAYER: i32 = 50;
const IN_MENU: i64 = 152;
const BOARD_SPAN: f64 = 16.0;
const BOARD_SCALE: f32 = 0.05;
const ORANGE: [f64; 3] = [1.0, 0.55, 0.25];
pub const DARK: [f64; 3] = [0.13, 0.14, 0.18];

type Parts = Map<String, Value>;

impl Work {
    pub fn sheet(&self, color: [f64; 3], layer: i32) -> Value {
        let mut sprite = self.blank("Sprite");
        sprite["figure"] = "Rounded".into();
        sprite["color"] = json!(color);
        sprite["layer"] = layer.into();
        sprite["on_screen"] = true.into();
        sprite
    }

    pub fn label(&self, words: &str, size: f64, layer: i32) -> Value {
        let mut text = self.blank("Text");
        text["words"] = words.into();
        text["size"] = json!(size);
        text["layer"] = layer.into();
        text["on_screen"] = true.into();
        text
    }

    pub fn button(&self, words: &str, layer: i32) -> Parts {
        Parts::from_iter([
            ("Sprite".into(), self.sheet(ORANGE, layer)),
            ("Text".into(), self.label(words, 0.5, layer + 1)),
            ("Press".into(), self.blank("Press")),
        ])
    }

    fn does(&self, parts: &mut Parts, deed: &str, what: &str) {
        let list = parts.entry(PART).or_insert_with(|| self.blank(PART));
        let mut list = list["list"].as_array().cloned().unwrap_or_default();
        list.push(connection("Click", deed, what));
        parts[PART]["list"] = list.into();
    }

    fn bar(&self, drag: bool, layer: i32) -> Parts {
        let mut bar = self.blank("Bar");
        bar["slides"] = drag.into();
        Parts::from_iter([("Sprite".into(), self.sheet(DARK, layer)), ("Bar".into(), bar)])
    }

    pub fn piece(
        &self,
        id: u32,
        parent: u32,
        name: &str,
        at: [f64; 2],
        size: [f64; 2],
        parts: Parts,
    ) -> Thing {
        let mut place = self.blank("Place");
        place["position"] = json!([at[0], at[1], 0.0]);
        place["scale"] = json!([size[0], size[1], 1.0]);
        let mut all = Parts::new();
        all.insert("Name".into(), json!({ "text": name }));
        all.insert("Place".into(), place);
        all.extend(parts);
        Thing {
            id,
            parent,
            parts: all,
            link: None,
            order: Vec::new(),
        }
    }

    pub fn add_gui(&mut self, kind: &str) {
        let name = self.word("add", kind);
        let name = self.free_name(&name, &mut crate::edits::Names::default());
        let id = self.document.fresh_id();
        let mut things = match kind {
            "list" | "grid" | "corner" => self.list_pieces(kind, id, &name),
            "button" => {
                let parts = self.button(self.t("add.play"), LAYER);
                vec![self.piece(id, 0, &name, [0.0, 0.0], [3.0, 1.0], parts)]
            }
            "field" => {
                let mut parts = self.bar(false, LAYER);
                parts.remove("Bar");
                let mut field = self.blank("Field");
                field["hint"] = self.t("add.hint").into();
                parts.insert("Field".into(), field);
                parts.insert("Text".into(), self.label("", 0.45, LAYER + 1));
                vec![self.piece(id, 0, &name, [0.0, 0.0], [5.0, 0.9], parts)]
            }
            "menu" => self.pause(id, &name),
            "label" => {
                let parts =
                    Parts::from_iter([("Text".into(), self.label(self.t("add.words"), 0.7, LAYER + 1))]);
                vec![self.piece(id, 0, &name, [0.0, 0.0], [1.0, 1.0], parts)]
            }
            "panel" | "image" => {
                let panel = kind == "panel";
                let mut sheet = self.sheet(if panel { DARK } else { [1.0; 3] }, LAYER - i32::from(panel));
                if !panel {
                    sheet["figure"] = "Square".into();
                }
                let size = if panel { [6.0, 4.0] } else { [2.0, 2.0] };
                let parts = Parts::from_iter([("Sprite".into(), sheet)]);
                vec![self.piece(id, 0, &name, [0.0, 0.0], size, parts)]
            }
            _ if crate::gadgets::KINDS.contains(&kind) => self.gadget(kind, id, &name).unwrap_or_default(),
            _ => {
                let slides = kind == "slider";
                let high = if slides { 0.35 } else { 0.5 };
                let parts = self.bar(slides, LAYER);
                vec![self.piece(id, 0, &name, [0.0, 0.0], [4.0, high], parts)]
            }
        };
        let around = if self.has_part(self.selection, "Rows") {
            Some(self.selection)
        } else {
            self.list_around(self.selection)
        };
        if let Some(list) = around.filter(|_| !matches!(kind, "menu" | "corner")) {
            let inside = self.document.state.things.iter();
            let count = inside.filter(|thing| thing.parent == list).count();
            things[0].parent = list;
            things[0].parts.remove("Dock");
            things[0].parts["Place"]["position"] = json!([count, 0.0, 0.0]);
        }
        let menu = self.menu_of(self.selection).filter(|_| kind != "menu");
        if let Some(board) = self.around(self.selection, "WorldPanel") {
            for thing in things.iter_mut().filter(|thing| thing.parent == 0) {
                thing.parent = board;
            }
        }
        if let Some(menu) = menu {
            for thing in &mut things {
                if thing.parent == 0 {
                    thing.parent = menu;
                }
                for name in ["Sprite", "Text"] {
                    if let Some(part) = thing.parts.get_mut(name) {
                        let layer = part["layer"].as_i64().unwrap_or(0);
                        part["layer"] = (layer + IN_MENU).into();
                    }
                }
            }
        }
        self.edit("", |state| state.things.extend(things.into_iter().map(Arc::new)));
        self.select(id);
    }

    pub fn add_board(&mut self, title: &str) {
        let mut board = self.blank("WorldPanel");
        board["span"] = json!(BOARD_SPAN);
        self.add(title, Parts::from_iter([("WorldPanel".into(), board)]), None, 1.5);
        let board = self.selection;
        let scale = crate::work::triple(thrust_core::math::Vec3::splat(BOARD_SCALE));
        self.set_field(board, "Place", "scale", scale, "");
        let id = self.document.fresh_id();
        let mut words = self.label(self.t("add.words"), 1.2, LAYER + 1);
        words["align"] = "Center".into();
        let rows = [
            ("panel", [0.0, 0.0], [BOARD_SPAN, 10.0], {
                Parts::from_iter([("Sprite".into(), self.sheet(DARK, LAYER - 1))])
            }),
            (
                "label",
                [0.0, 2.0],
                [1.0, 1.0],
                Parts::from_iter([("Text".into(), words)]),
            ),
            ("button", [0.0, -2.0], [6.0, 2.0], {
                let mut parts = self.button(self.t("add.play"), LAYER);
                parts["Text"]["size"] = json!(1.0);
                parts
            }),
        ];
        let rows = (id..).zip(rows).map(|(id, (kind, place, size, parts))| {
            Arc::new(self.piece(id, board, &self.word("add", kind), place, size, parts))
        });
        let rows: Vec<_> = rows.collect();
        self.edit("", |state| state.things.extend(rows));
        self.select(board);
    }

    pub fn show_interface(&mut self) {
        if self.around(self.selection, "WorldPanel").is_none() {
            self.open_board();
        }
    }

    fn pause(&mut self, id: u32, name: &str) -> Vec<Thing> {
        let layer = LAYER + 150;
        let ids: Vec<_> = (0..8).map(|_| self.document.fresh_id()).collect();
        let mut shade = self.sheet([0.0; 3], layer);
        shade["figure"] = "Square".into();
        shade["opacity"] = json!(0.6);
        let menu = Parts::from_iter([("Menu".into(), self.blank("Menu"))]);
        let mut back = self.button(self.t("menu.go_on"), layer + 1);
        self.does(&mut back, "Close", "");
        let mut volume = self.bar(true, layer + 1);
        volume["Bar"]["tunes"] = "Volume".into();
        let mut out = self.button(self.t("menu.leave"), layer + 1);
        self.does(&mut out, "Quit", "");
        let mut save = self.button(self.t("menu.save"), layer + 1);
        self.does(&mut save, "Save", "game");
        self.does(&mut save, "Close", "");
        let mut load = self.button(self.t("menu.load"), layer + 1);
        self.does(&mut load, "Load", "game");
        let words = |text: Value| Parts::from_iter([("Text".to_owned(), text)]);
        let title = words(self.label(self.t("menu.pause"), 1.0, layer + 1));
        let hint = words(self.label(self.t("menu.volume"), 0.4, layer + 1));
        let shade = Parts::from_iter([("Sprite".into(), shade)]);
        let mut top = self.piece(id, 0, name, [0.0, 0.0], [1.0, 1.0], menu);
        if let Some(place) = top.parts.get_mut("Place") {
            place["scale"] = json!([1.0, 1.0, 1.0]);
        }
        vec![
            top,
            self.piece(ids[0], id, self.t("menu.shade"), [0.0, 0.0], [60.0, 20.0], shade),
            self.piece(ids[1], id, self.t("menu.title"), [0.0, 2.6], [1.0, 1.0], title),
            self.piece(ids[2], id, self.t("menu.go_on"), [0.0, 1.35], [4.0, 1.0], back),
            self.piece(ids[3], id, self.t("menu.volume"), [0.0, -0.95], [1.0, 1.0], hint),
            self.piece(
                ids[4],
                id,
                self.t("menu.slider"),
                [0.0, -1.5],
                [4.0, 0.35],
                volume,
            ),
            self.piece(ids[5], id, self.t("menu.leave"), [0.0, -2.6], [4.0, 1.0], out),
            self.piece(ids[6], id, self.t("menu.save"), [-1.05, 0.1], [1.9, 1.0], save),
            self.piece(ids[7], id, self.t("menu.load"), [1.05, 0.1], [1.9, 1.0], load),
        ]
    }
}
