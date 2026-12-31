use crate::document::Thing;
use crate::gui::{DARK, LAYER};
use crate::signals::{PART, connection};
use crate::work::Work;
use serde_json::{Map, Value, json};

pub const KINDS: [&str; 17] = [
    "switch", "checkbox", "radio", "tabs", "choice", "dropdown", "ring", "hearts", "typing", "notice", "bag",
    "data", "hinted", "number", "notes", "window", "roll",
];
const LINE: [f64; 2] = [4.0, 0.8];
const PAGE: [f64; 2] = [7.0, 4.0];
const LIGHT: [f64; 3] = [0.22, 0.24, 0.3];
const ORANGE: [f64; 3] = [1.0, 0.55, 0.25];
const RED: [f64; 3] = [0.92, 0.26, 0.3];
const CELLS: usize = 8;
const LINES: usize = 10;

type Parts = Map<String, Value>;

const CORNER: f64 = 0.25;

fn within(at: [f64; 2], size: [f64; 2], outer: [f64; 2]) -> [[f64; 2]; 2] {
    [
        [at[0] / outer[0], at[1] / outer[1]],
        [size[0] / outer[0], size[1] / outer[1]],
    ]
}

impl Work {
    fn dressed(&self, parts: &mut Parts, part: &str, fields: &[(&str, Value)]) {
        let own = parts.entry(part).or_insert_with(|| self.blank(part));
        for (field, value) in fields {
            own[*field] = value.clone();
        }
    }

    fn line(&self, words: &str, layer: i32) -> Parts {
        let mut parts = self.button(words, layer);
        parts["Sprite"]["color"] = json!(DARK);
        parts["Text"]["align"] = "Left".into();
        parts["Text"]["size"] = json!(0.42);
        parts
    }

    fn marked(&self, words: &str, layer: i32, fields: &[(&str, Value)]) -> Parts {
        let mut parts = self.line(words, layer);
        self.dressed(&mut parts, "Toggle", fields);
        parts
    }

    fn column(&self, layer: i32, flow: &str) -> Parts {
        let mut parts = Parts::from_iter([("Sprite".to_owned(), self.sheet(DARK, layer))]);
        self.dressed(&mut parts, "Rows", &[("flow", flow.into())]);
        parts
    }

    fn wired(&self, parts: &mut Parts, when: &str, does: &str, to: &str) {
        let mut own = connection(when, does, "");
        own["to"] = to.into();
        self.dressed(parts, PART, &[("list", json!([own]))]);
    }

    fn numbered(&self, key: &'static str, number: usize) -> String {
        format!("{} {number}", self.t(key))
    }

    fn radio(&mut self, id: u32, name: &str) -> Vec<Thing> {
        let top = self.column(LAYER, "Column");
        let mut things = vec![self.piece(id, 0, name, [0.0; 2], [4.0, 3.0], top)];
        for place in 1..=3 {
            let words = self.numbered("add.variant", place);
            let fields = [
                ("tick", "Dot".into()),
                ("group", name.into()),
                ("value", words.clone().into()),
                ("on", (place == 1).into()),
            ];
            let parts = self.marked(&words, LAYER + 1, &fields);
            let own = self.document.fresh_id();
            let at = [place as f64 - 1.0, 0.0];
            things.push(self.piece(own, id, &format!("{name}: {words}"), at, LINE, parts));
        }
        things
    }

    fn tabs(&mut self, id: u32, name: &str) -> Vec<Thing> {
        let mut ground = Parts::from_iter([("Sprite".to_owned(), self.sheet(DARK, LAYER))]);
        ground["Sprite"]["figure"] = "Square".into();
        let mut things = vec![self.piece(id, 0, name, [0.0; 2], PAGE, ground)];
        let wide = PAGE[0] / 3.0;
        for place in 0..3 {
            let words = self.numbered("add.page", place + 1);
            let page = format!("{name}: {words}");
            let mut parts = self.button(&words, LAYER + 1);
            parts["Sprite"]["color"] = json!(LIGHT);
            parts["Text"]["size"] = json!(0.42);
            let fields = [
                ("tick", "Whole".into()),
                ("group", name.into()),
                ("opens", page.clone().into()),
                ("on", (place == 0).into()),
            ];
            self.dressed(&mut parts, "Toggle", &fields);
            let at = [(place as f64 - 1.0) * wide, PAGE[1] * 0.5 - 0.5];
            let [at, size] = within(at, [wide - 0.2, 0.7], PAGE);
            let own = self.document.fresh_id();
            things.push(self.piece(own, id, &format!("{name}: {}", place + 1), at, size, parts));
            let [at, size] = within([0.0, -0.4], [PAGE[0] - 0.4, PAGE[1] - 1.2], PAGE);
            let mut sheet = self.sheet(LIGHT, LAYER + 1);
            sheet["figure"] = "Square".into();
            let own = self.document.fresh_id();
            let parts = Parts::from_iter([
                ("Sprite".to_owned(), sheet),
                ("Text".to_owned(), self.label(&words, 0.5, LAYER + 2)),
            ]);
            things.push(self.piece(own, id, &page, at, size, parts));
        }
        things
    }

    fn dropdown(&mut self, id: u32, name: &str) -> Vec<Thing> {
        let list = format!("{name}: {}", self.word("add", "list"));
        let shows = format!("choice_{id}");
        let first = self.numbered("add.variant", 1);
        let mut head = self.button(&format!("{{{shows}}}"), LAYER);
        head["Sprite"]["color"] = json!(LIGHT);
        head["Text"]["size"] = json!(0.42);
        let fields = [("tick", "Whole".into()), ("opens", list.clone().into())];
        self.dressed(&mut head, "Toggle", &fields);
        self.dressed(
            &mut head,
            PART,
            &[(
                "list",
                json!([{
                    "when": "Start", "of": "", "does": "Set", "to": "", "what": format!("{shows} = {first}"),
                    "only": "", "wait": 0.0, "once": false,
                }]),
            )],
        );
        let mut things = vec![self.piece(id, 0, name, [0.0; 2], LINE, head)];
        let page = self.document.fresh_id();
        let [at, size] = within([0.0, -2.25], [4.0, 2.8], LINE);
        let rows = self.column(LAYER + 20, "Column");
        things.push(self.piece(page, id, &list, at, size, rows));
        for place in 1..=3 {
            let words = self.numbered("add.variant", place);
            let fields = [
                ("tick", "Dot".into()),
                ("group", name.into()),
                ("value", words.clone().into()),
                ("shows", shows.clone().into()),
                ("on", (place == 1).into()),
            ];
            let mut parts = self.marked(&words, LAYER + 21, &fields);
            self.wired(&mut parts, "Click", "Flip", name);
            let own = self.document.fresh_id();
            let at = [place as f64 - 1.0, 0.0];
            things.push(self.piece(own, page, &format!("{name}: {words}"), at, LINE, parts));
        }
        things
    }

    fn bag(&mut self, id: u32, name: &str) -> Vec<Thing> {
        let mut top = self.column(LAYER, "Grid");
        self.dressed(&mut top, "Rows", &[("cells", 4.into())]);
        let mut things = vec![self.piece(id, 0, name, [0.0; 2], [5.0, 3.0], top)];
        for place in 0..CELLS {
            let mut parts = Parts::from_iter([("Sprite".to_owned(), self.sheet(LIGHT, LAYER + 1))]);
            self.dressed(&mut parts, "Holder", &[]);
            let cell = self.document.fresh_id();
            let title = format!("{name}: {} {}", self.word("add", "cell"), place + 1);
            things.push(self.piece(cell, id, &title, [place as f64, 0.0], [1.1; 2], parts));
            if place > 1 {
                continue;
            }
            let words = self.numbered("add.item", place + 1);
            let mut parts = Parts::from_iter([
                ("Sprite".to_owned(), self.sheet([ORANGE, RED][place], LAYER + 2)),
                (
                    "Text".to_owned(),
                    self.label(&(place + 1).to_string(), 0.4, LAYER + 3),
                ),
            ]);
            self.dressed(&mut parts, "Drag", &[]);
            self.dressed(&mut parts, "Tip", &[("words", words.clone().into())]);
            let own = self.document.fresh_id();
            let title = format!("{name}: {words}");
            things.push(self.piece(own, cell, &title, [0.0; 2], [0.8; 2], parts));
        }
        things
    }

    fn data(&mut self, id: u32, name: &str) -> Vec<Thing> {
        let mut top = self.column(LAYER, "Column");
        let items: Vec<_> = (1..=3).map(|place| self.numbered("add.item", place)).collect();
        self.dressed(&mut top, "Each", &[("of", items.join("; ").into())]);
        let line = self.line("{number}. {item}", LAYER + 1);
        let own = self.document.fresh_id();
        let title = format!("{name}: {}", self.t("add.row"));
        vec![
            self.piece(id, 0, name, [0.0; 2], [4.0, 3.0], top),
            self.piece(own, id, &title, [0.0; 2], LINE, line),
        ]
    }

    fn typed(&self, size: [f64; 2], fields: &[(&str, Value)]) -> Parts {
        let mut parts = Parts::from_iter([
            ("Sprite".to_owned(), self.sheet(DARK, LAYER)),
            ("Text".to_owned(), self.label("", 0.45, LAYER + 1)),
        ]);
        self.dressed(&mut parts, "Field", fields);
        self.dressed(&mut parts, "Text", &[("line", json!(size[0] - 0.6))]);
        parts
    }

    fn window(&mut self, id: u32, name: &str) -> Vec<Thing> {
        let mut ground = Parts::from_iter([("Sprite".to_owned(), self.sheet(DARK, LAYER + 40))]);
        ground["Sprite"]["corner"] = json!(CORNER);
        self.dressed(&mut ground, "Drag", &[("returns", false.into())]);
        let mut things = vec![self.piece(id, 0, name, [0.0; 2], PAGE, ground)];
        let title = Parts::from_iter([("Text".to_owned(), self.label(name, 0.5, LAYER + 41))]);
        let [at, size] = within([-0.4, PAGE[1] * 0.5 - 0.5], [1.0; 2], PAGE);
        let own = self.document.fresh_id();
        let head = format!("{name}: {}", self.word("add", "label"));
        things.push(self.piece(own, id, &head, at, size, title));
        let mut cross = self.button("×", LAYER + 41);
        cross["Sprite"]["color"] = json!(RED);
        cross["Text"]["size"] = json!(0.42);
        self.wired(&mut cross, "Click", "Hide", name);
        let corner = [PAGE[0] * 0.5 - 0.5, PAGE[1] * 0.5 - 0.5];
        let [at, size] = within(corner, [0.7; 2], PAGE);
        let own = self.document.fresh_id();
        things.push(self.piece(own, id, &format!("{name}: ×"), at, size, cross));
        things
    }

    fn roll(&mut self, id: u32, name: &str) -> Vec<Thing> {
        let mut top = self.column(LAYER, "Column");
        let fields = [("shown", 4.into()), ("pulls", true.into())];
        self.dressed(&mut top, "Rows", &fields);
        let mut things = vec![self.piece(id, 0, name, [0.0; 2], [4.0, 4.0], top)];
        for place in 0..LINES {
            let words = self.numbered("add.row", place + 1);
            let parts = self.line(&words, LAYER + 1);
            let own = self.document.fresh_id();
            let at = [place as f64, 0.0];
            things.push(self.piece(own, id, &format!("{name}: {words}"), at, LINE, parts));
        }
        things
    }

    pub fn gadget(&mut self, kind: &str, id: u32, name: &str) -> Option<Vec<Thing>> {
        let words = self.word("add", kind);
        let (size, parts) = match kind {
            "radio" => return Some(self.radio(id, name)),
            "tabs" => return Some(self.tabs(id, name)),
            "dropdown" => return Some(self.dropdown(id, name)),
            "bag" => return Some(self.bag(id, name)),
            "data" => return Some(self.data(id, name)),
            "window" => return Some(self.window(id, name)),
            "roll" => return Some(self.roll(id, name)),
            "number" => {
                let shows = format!("number_{id}");
                let fields = [
                    ("numbers", true.into()),
                    ("hint", "0".into()),
                    ("shows", shows.into()),
                ];
                ([2.4, 0.9], self.typed([2.4, 0.9], &fields))
            }
            "notes" => {
                let hint = self.t("add.hint");
                let fields = [
                    ("lines", true.into()),
                    ("most", 300.into()),
                    ("hint", hint.into()),
                ];
                let mut parts = self.typed([6.0, 3.0], &fields);
                parts["Sprite"]["corner"] = json!(CORNER);
                ([6.0, 3.0], parts)
            }
            "switch" => (LINE, self.marked(&words, LAYER, &[("at_right", true.into())])),
            "checkbox" => (LINE, self.marked(&words, LAYER, &[("tick", "Check".into())])),
            "choice" => {
                let mut parts = self.button("", LAYER);
                parts["Sprite"]["color"] = json!(DARK);
                parts["Text"]["size"] = json!(0.42);
                let options: Vec<_> = (1..=3).map(|place| self.numbered("add.variant", place)).collect();
                self.dressed(&mut parts, "Choice", &[("options", options.join("; ").into())]);
                (LINE, parts)
            }
            "ring" | "hearts" => {
                let ring = kind == "ring";
                let mut sheet = self.sheet(DARK, LAYER);
                if ring {
                    sheet["figure"] = "Circle".into();
                }
                let mut parts = Parts::from_iter([("Sprite".to_owned(), sheet)]);
                let gauge = if ring { "Ring" } else { "Pieces" };
                let color = if ring { ORANGE } else { RED };
                let fields = [("gauge", gauge.into()), ("color", json!(color))];
                self.dressed(&mut parts, "Bar", &fields);
                (if ring { [1.6; 2] } else { [4.0, 0.8] }, parts)
            }
            "typing" => {
                let mut text = self.label(self.t("add.story"), 0.45, LAYER + 1);
                text["line"] = json!(8.0);
                let mut parts = Parts::from_iter([("Text".to_owned(), text)]);
                let fields = [("entry", "Letters".into()), ("seconds", json!(3.0))];
                self.dressed(&mut parts, "Appear", &fields);
                ([1.0; 2], parts)
            }
            "notice" => {
                let mut parts = self.button(self.t("add.news"), LAYER + 100);
                parts["Sprite"]["color"] = json!(LIGHT);
                parts["Text"]["size"] = json!(0.45);
                self.dressed(&mut parts, "Appear", &[("entry", "FromTop".into())]);
                self.wired(&mut parts, "Click", "Hide", "");
                ([6.0, 1.2], parts)
            }
            "hinted" => {
                let mut parts = self.button("?", LAYER);
                self.dressed(&mut parts, "Tip", &[("words", self.t("add.news").into())]);
                self.dressed(&mut parts, "Feel", &[]);
                ([1.0; 2], parts)
            }
            _ => return None,
        };
        Some(vec![self.piece(id, 0, name, [0.0; 2], size, parts)])
    }
}
