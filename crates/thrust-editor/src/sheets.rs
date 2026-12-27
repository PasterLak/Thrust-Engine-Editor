use crate::document::Thing;
use crate::edits::{merged, one};
use crate::tiled::Chart;
use crate::work::{Mood, Work};
use serde_json::{Value, json};
use thrust_core::math::Vec3;
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id, with_alpha};
use thrust_wire::text;

const LINE: f32 = 26.0;
const WIDE: f32 = 190.0;
const SHOWN: usize = 7;

struct Sheet {
    id: u32,
    name: String,
    layer: i64,
    hidden: bool,
}

fn layer_of(tiles: &Value) -> i64 {
    tiles.get("layer").and_then(Value::as_i64).unwrap_or(0)
}

impl Work {
    pub fn put_chart(&mut self, name: &str, chart: &Chart, at: Option<Vec3>) {
        if !self.flat {
            return self.tell(self.t("tiled.flat"), Mood::Bad);
        }
        let mut things = chart.things.clone();
        for thing in &mut things {
            for (part, value) in thing.parts.iter_mut().filter(|(part, _)| *part != "Name") {
                *value = merged(self.blank(part), value);
            }
        }
        for picture in &chart.small {
            self.set_import(picture, "filter", "sharp".into(), &"scene".into());
        }
        let spot = at.unwrap_or_else(|| self.spot()).round();
        self.put(&things, spot);
        let mut words = format!("{name}. {}: {}", self.t("tiled.layers"), chart.layers);
        if chart.missed > 0 {
            words += &format!(". {}: {}", self.t("tiled.missed"), chart.missed);
        }
        self.tell(&words, Mood::Good);
    }

    fn sheets(&self) -> Vec<Sheet> {
        let state = &self.document.state;
        let parent = state.find(self.selection).map_or(0, |thing| thing.parent);
        let near = state.things.iter().filter(|thing| thing.parent == parent);
        let mut found: Vec<_> = near
            .filter_map(|thing| {
                let tiles = thing.parts.get("Tiles")?;
                Some(Sheet {
                    id: thing.id,
                    name: thing.name().to_owned(),
                    layer: layer_of(tiles),
                    hidden: tiles.get("hidden").and_then(Value::as_bool) == Some(true),
                })
            })
            .collect();
        found.reverse();
        found.sort_by_key(|sheet| -sheet.layer);
        found
    }

    fn choose_sheet(&mut self, id: u32) {
        let picture = |work: &Self, id: u32| {
            let tiles = work.part(id, "Tiles").unwrap_or_default();
            text(&tiles, "picture").to_owned()
        };
        if picture(self, id) != picture(self, self.selection) {
            (self.brush, self.bricks) = (self.brush.and(Some('0')), None);
        }
        self.select(id);
    }

    fn add_sheet(&mut self, top: i64) {
        let Some(mut tiles) = self.part(self.selection, "Tiles") else {
            return;
        };
        let own = self.document.state.find(self.selection);
        let parent = own.map_or(0, |thing| thing.parent);
        tiles["map"] = "".into();
        tiles["hidden"] = false.into();
        tiles["layer"] = json!(top + 1);
        let mut parts = one("Tiles", tiles);
        parts.insert("Name".into(), json!({ "text": self.t("sheets.fresh") }));
        parts.insert(
            "Place".into(),
            self.part(self.selection, "Place").unwrap_or_default(),
        );
        let fresh = Thing {
            id: u32::MAX,
            parent,
            parts,
            link: None,
            order: Vec::new(),
        };
        self.put(&[fresh], Vec3::ZERO);
        self.brush = self.brush.or(Some('0'));
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, corner: [f32; 2]) -> bool {
    let sheets = work.sheets();
    let shown = sheets.len().min(SHOWN);
    let place = Rect::new(corner[0], corner[1], WIDE, (shown + 1) as f32 * LINE + 8.0);
    ui.draw.fill(place, 8.0, with_alpha(Theme::panel(), 225));
    let mut inner = place.inset(4.0, 4.0);
    let mut head = inner.take_top(LINE);
    let plus = head.take_right(LINE);
    let title = work.t("sheets");
    ui.draw
        .label(head.inset(6.0, 0.0), title, Theme::SMALL, Theme::faint(), 0.0);
    if ui.icon_button("sheet-add", plus, Icon::Plus, Tone::Quiet, work.t("sheets.add")) {
        let top = sheets.first().map_or(0, |sheet| sheet.layer);
        work.add_sheet(top);
        return true;
    }
    let turned = ui.scroll("sheets", inner, sheets.len() as f32 * LINE);
    ui.draw.push_clip(inner);
    for (index, sheet) in sheets.iter().enumerate() {
        let mut line = Rect::new(inner.x, inner.y + index as f32 * LINE - turned, inner.w, LINE);
        if line.bottom() < inner.y || line.y > inner.bottom() {
            continue;
        }
        let whole = line;
        let eye = line.take_right(LINE);
        let over_list = ui.over(inner);
        let eyed = ui.touch(id(("sheet-eye", sheet.id)), eye);
        if eyed.clicked && over_list {
            work.hide(&[sheet.id], !sheet.hidden);
        }
        ui.tooltip(eyed, eye, work.t("things.eye"));
        let held = ui.touch(id(("sheet", sheet.id)), line);
        if held.clicked && over_list {
            work.choose_sheet(sheet.id);
        }
        if sheet.id == work.selection {
            ui.draw
                .fill(whole, Theme::RADIUS, with_alpha(Theme::accent(), 46));
        } else if held.over {
            ui.draw.fill(whole, Theme::RADIUS, Theme::raised());
        }
        let ink = if sheet.hidden {
            Theme::faint()
        } else {
            Theme::text()
        };
        let mark = if sheet.hidden {
            Theme::accent()
        } else {
            Theme::faint()
        };
        ui.icon(Icon::Eye, eye.center(), 13.0, mark);
        ui.draw
            .label(line.inset(6.0, 0.0), &sheet.name, Theme::SMALL, ink, 0.0);
    }
    ui.draw.pop_clip();
    ui.over(place)
}
